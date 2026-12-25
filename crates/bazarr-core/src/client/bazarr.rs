use super::BazarrClientBuilder;
use crate::Result;
use crate::base_url::BaseUrl;
use crate::call::{Call, Decode, StatusError};
use crate::error::{ApiError, Endpoint, Error};
use crate::models::{MediaTarget, SubtitleFlags, SubtitleUpload};
use crate::transport::{Incoming, Outgoing, Target, Transport};
use reqwest::{Method, StatusCode};
use secrecy::SecretString;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Supplies the retry delay when a `429` response omits `Retry-After`.
const DEFAULT_RETRY_AFTER: Duration = Duration::from_mins(1);

/// Sends authenticated requests to one Bazarr server.
///
#[cfg_attr(
    feature = "config",
    doc = "Build one with [`BazarrClient::builder`] or [`BazarrClient::from_config`]."
)]
#[cfg_attr(
    not(feature = "config"),
    doc = "Build one with [`BazarrClient::builder`] (or enable the `config` feature for `BazarrClient::from_config`)."
)]
/// Endpoints are grouped behind resource handles such as
/// [`BazarrClient::system`] and [`BazarrClient::subtitles`];
/// [`BazarrClient::request`] reaches any other route. Cloning is inexpensive,
/// and every clone shares one connection pool.
///
/// Returned futures are `Send` and require a Tokio runtime. Dropping a future
/// aborts the in-flight HTTP request: reads are cancel safe, while writes are
/// not because Bazarr may already have applied or queued the change.
///
/// Methods take id newtypes, so a raw integer is rejected at compile time
/// rather than sent as an unchecked id:
///
/// # Examples
///
/// ```compile_fail,E0308
/// use bazarr_core::BazarrClient;
/// use bazarr_core::models::Paging;
///
/// async fn history(client: &BazarrClient) -> bazarr_core::Result<()> {
///     client.history().episodes(Paging::default(), Some(42)).await?;
///     Ok(())
/// }
/// ```
#[derive(Clone)]
pub struct BazarrClient {
    inner: Arc<Inner>,
}

struct Inner {
    transport: Box<dyn Transport>,
    base_url: BaseUrl,
    /// Holds the configured API key so error messages can mask it.
    api_key: Option<SecretString>,
}

impl fmt::Debug for BazarrClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BazarrClient")
            .field("base_url", &self.inner.base_url.as_str())
            .finish_non_exhaustive()
    }
}

impl BazarrClient {
    /// Starts building a client.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::{BaseUrl, BazarrClient, SecretString};
    /// use std::time::Duration;
    ///
    /// let client = BazarrClient::builder()
    ///     .base_url(BaseUrl::parse("http://localhost:6767")?)
    ///     .api_key(SecretString::from("example-key"))
    ///     .timeout(Duration::from_secs(10))
    ///     .build()?;
    /// assert!(format!("{client:?}").contains("http://localhost:6767/"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn builder() -> BazarrClientBuilder {
        BazarrClientBuilder::default()
    }

    /// Builds a client from resolved configuration, as
    /// [`BazarrClientBuilder::build`] does with its base URL, API key and
    /// timeouts.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::{BazarrClient, Config, SecretString};
    ///
    /// let config = Config {
    ///     api_key: Some(SecretString::from("example-key")),
    ///     ..Config::default()
    /// };
    /// let client = BazarrClient::from_config(&config)?;
    /// assert!(format!("{client:?}").contains("http://localhost:6767/"));
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`BazarrClientBuilder::build`].
    #[cfg(feature = "config")]
    pub fn from_config(config: &crate::Config) -> Result<Self> {
        let mut builder = Self::builder()
            .base_url(config.base_url.clone())
            .timeout(config.http.timeout)
            .transfer_timeout(config.http.transfer_timeout);
        if let Some(api_key) = &config.api_key {
            builder = builder.api_key(api_key.clone());
        }
        builder.build()
    }

    /// Wraps a transport in a client.
    pub(crate) fn from_transport(
        transport: Box<dyn Transport>,
        base_url: BaseUrl,
        api_key: Option<SecretString>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                transport,
                base_url,
                api_key,
            }),
        }
    }

    /// Sends `call` and decodes its response.
    ///
    /// A 3xx status becomes [`Error::Redirected`]. Any other non-success
    /// status becomes [`Error::Api`] unless [`execute`](Self::execute) maps it
    /// or the call decodes that status or maps it to another error. A
    /// success body is decoded as the call describes, and one that does not
    /// decode becomes [`Error::Deserialization`] naming the route.
    pub(crate) async fn send<T>(&self, call: Call<T>) -> Result<T> {
        let Call {
            method,
            path,
            query,
            body,
            decode,
            decode_status,
            status_error,
        } = call;
        let route_method = method.clone();
        let incoming = self
            .execute(Outgoing {
                method,
                target: Target::Call { path, query, body },
            })
            .await?;
        self.respond(
            incoming,
            Expected {
                decode: &decode,
                decode_status,
                status_error,
            },
            Endpoint::new(route_method, path),
        )
    }

    /// Turns a response into the output `expected` describes, or into the
    /// error its status means.
    pub(super) fn respond<T>(
        &self,
        incoming: Incoming,
        expected: Expected<'_, T>,
        endpoint: Endpoint,
    ) -> Result<T> {
        let Incoming {
            status,
            url,
            location,
            body,
            ..
        } = incoming;
        if status.is_redirection() {
            return Err(Error::Redirected {
                status: status.as_u16(),
                location: location.and_then(|location| redirect_origin(&url, &location)),
            });
        }
        if status.is_success() {
            return expected.decode.apply(&body).map_err(|source| {
                let error = Error::Deserialization {
                    endpoint,
                    source: source.into(),
                };
                tracing::debug!(
                    error = %error.public_message(),
                    cause = causes(&error).map(tracing::field::display),
                    "API response rejected"
                );
                error
            });
        }
        if expected.decode_status == Some(status)
            && let Ok(output) = expected.decode.apply(&body)
        {
            return Ok(output);
        }
        let response = self.refusal(endpoint.method().clone(), status, &body);
        if let Some((mapped, error)) = expected.status_error
            && mapped == status
        {
            return Err(error.into_error(response));
        }
        Err(Error::Api(response))
    }

    /// Reads what Bazarr answered with a non-success `status`.
    fn refusal(&self, method: Method, status: StatusCode, body: &[u8]) -> ApiError {
        ApiError::from_body(method, status.as_u16(), body, self.inner.api_key.as_ref())
    }

    /// Maps 401, 403 and 429 to their errors and passes any other status on.
    fn check_status(&self, method: Method, incoming: Incoming) -> Result<Incoming> {
        let response = || self.refusal(method, incoming.status, &incoming.body);
        match incoming.status {
            StatusCode::UNAUTHORIZED => Err(Error::Authentication {
                response: response(),
            }),
            StatusCode::FORBIDDEN => Err(Error::Forbidden {
                response: response(),
            }),
            StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited {
                retry_after: incoming.retry_after.unwrap_or(DEFAULT_RETRY_AFTER),
                response: response(),
            }),
            _ => Ok(incoming),
        }
    }

    /// Performs the round trip and maps the statuses whose meaning does not
    /// depend on the endpoint: 401, 403 and 429.
    ///
    /// Its span and events name the route template, or `raw` for a raw request,
    /// never the URL or query, which can carry private text such as subtitle
    /// paths.
    #[tracing::instrument(
        skip_all,
        fields(method = %outgoing.method, route = %outgoing.target)
    )]
    pub(super) async fn execute(&self, outgoing: Outgoing) -> Result<Incoming> {
        let started = Instant::now();
        let method = outgoing.method.clone();
        let result = self
            .inner
            .transport
            .execute(outgoing)
            .await
            .and_then(|incoming| self.check_status(method, incoming));
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        match &result {
            Ok(incoming) => {
                tracing::debug!(
                    status = incoming.status.as_u16(),
                    elapsed_ms,
                    "API response"
                );
            }
            Err(error) => {
                tracing::debug!(
                    error = %error.public_message(),
                    cause = causes(error).map(tracing::field::display),
                    elapsed_ms,
                    "API request failed"
                );
            }
        }
        result
    }
}

// Client futures must be `Send` so callers can spawn them on a multi-threaded
// runtime. The closure is only type-checked, never called.
const _: fn(&BazarrClient, MediaTarget, SubtitleFlags, SubtitleUpload) =
    |client, target, flags, upload| {
        fn assert_send<T: Send>(_future: T) {}
        assert_send(client.system().status());
        assert_send(client.subtitles().upload(target, "en", flags, upload));
        assert_send(
            client
                .request(Method::GET, ["api", "system", "status"])
                .send::<serde_json::Value>(),
        );
    };

/// Joins the causes behind `error`, which its public message leaves out, or
/// returns `None` when it has none.
///
/// The error types keep URLs and body values out of their causes, so the text
/// is safe to log.
fn causes(error: &Error) -> Option<String> {
    let mut causes = Vec::new();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        causes.push(cause.to_string());
        source = cause.source();
    }
    (!causes.is_empty()).then(|| causes.join(": "))
}

/// Holds how a response becomes an output: its decoder, a non-success
/// status decoded like a success, and a status mapped to its own error.
pub(super) struct Expected<'a, T> {
    pub(super) decode: &'a Decode<T>,
    pub(super) decode_status: Option<StatusCode>,
    pub(super) status_error: Option<(StatusCode, StatusError)>,
}

/// Returns the scheme, host and port of `location` resolved against `url`, or
/// `None` when it does not resolve to a URL with a host.
///
/// The path, query and userinfo are dropped because they can carry secrets.
fn redirect_origin(url: &reqwest::Url, location: &str) -> Option<String> {
    let target = url.join(location).ok()?;
    let origin = target.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}
