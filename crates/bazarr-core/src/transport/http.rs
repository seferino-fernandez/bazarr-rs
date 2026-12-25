use crate::base_url::BaseUrl;
use crate::call::{Body, Route, Segments};
use crate::error::{ConfigError, Error, HttpCause, HttpError, MAX_ERROR_BODY_BYTES};
use crate::wire::Pairs;
use crate::{Result, error::TimeoutKind};
use bytes::Bytes;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use reqwest::{Method, StatusCode, Url};
use secrecy::{ExposeSecret, SecretString};
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, SystemTime};

const API_KEY_HEADER: &str = "X-API-KEY";
const USER_AGENT: &str = concat!("bazarr-rs/", env!("CARGO_PKG_VERSION"));
/// Bounds opening a connection, separately from the request and transfer
/// limits.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Performs a round trip without knowing the endpoint's output type.
pub(crate) trait Transport: Send + Sync + fmt::Debug {
    fn execute(
        &self,
        outgoing: Outgoing,
    ) -> Pin<Box<dyn Future<Output = Result<Incoming>> + Send + '_>>;
}

/// Holds one request's method and wire representation.
#[derive(Debug)]
pub(crate) struct Outgoing {
    pub(crate) method: Method,
    pub(crate) target: Target,
}

/// Names what a request addresses and carries: a typed call or a raw request.
#[derive(Debug)]
pub(crate) enum Target {
    /// A typed endpoint call.
    Call {
        /// Contains the endpoint path as its segments.
        path: Segments,
        /// Contains the query-string pairs in wire order.
        query: Pairs,
        /// Contains the request body.
        body: Body,
    },
    /// A request built through [`Request`](crate::Request).
    Raw {
        /// Contains the path segments under the base URL.
        path: Vec<String>,
        /// Contains the encoded query string, when one was set.
        query: Option<String>,
        /// Contains the request body.
        body: RawBody,
    },
}

/// Names the target in logs: a typed call by its route template, such as
/// `/api/series`, and a raw request as `raw`, because its path is the
/// caller's own text.
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Call { path, .. } => Route(path).fmt(f),
            Self::Raw { .. } => f.write_str("raw"),
        }
    }
}

/// Describes the body of a raw request.
#[derive(Debug)]
pub(crate) enum RawBody {
    /// Sends no body.
    None,
    /// Sends an `application/x-www-form-urlencoded` body.
    Form(String),
    /// Sends an `application/json` body.
    Json(Vec<u8>),
}

/// Holds the response metadata and body.
///
/// A success body is read in full. A non-success body from the HTTP transport
/// stops one byte past [`MAX_ERROR_BODY_BYTES`].
#[derive(Debug)]
pub(crate) struct Incoming {
    pub(crate) status: StatusCode,
    pub(crate) url: Url,
    /// Holds the `Retry-After` delay, when the header is present and valid.
    pub(crate) retry_after: Option<Duration>,
    /// Holds the raw `Location` header, when present.
    pub(crate) location: Option<String>,
    pub(crate) body: Bytes,
}

/// Sends authenticated requests through reqwest.
#[derive(Debug)]
pub(crate) struct HttpTransport {
    http: reqwest::Client,
    base_url: BaseUrl,
    /// Holds the key header to add to each request when the reqwest client was
    /// supplied by the caller, which this crate cannot give a default header.
    api_key: Option<HeaderValue>,
    /// Bounds each request other than an upload.
    timeout: Duration,
    /// Bounds an upload, which can take longer than an ordinary request.
    transfer_timeout: Duration,
}

/// Holds the settings an [`HttpTransport`] is built from.
pub(crate) struct HttpSettings<'a> {
    pub(crate) base_url: BaseUrl,
    pub(crate) api_key: &'a SecretString,
    pub(crate) timeout: Duration,
    pub(crate) transfer_timeout: Duration,
    /// Holds a caller-supplied reqwest client to send through.
    pub(crate) http: Option<reqwest::Client>,
}

impl HttpTransport {
    pub(crate) fn new(settings: HttpSettings<'_>) -> Result<Self> {
        let HttpSettings {
            base_url,
            api_key,
            timeout,
            transfer_timeout,
            http,
        } = settings;
        // The source error is intentionally dropped: it can echo raw header
        // bytes, which would leak the secret API key into logs.
        let mut value = HeaderValue::from_str(api_key.expose_secret())
            .map_err(|_invalid| Error::Config(ConfigError::InvalidApiKeyHeader))?;
        value.set_sensitive(true);

        if let Some(http) = http {
            return Ok(Self {
                http,
                base_url,
                api_key: Some(value),
                timeout,
                transfer_timeout,
            });
        }

        let mut headers = HeaderMap::new();
        headers.insert(API_KEY_HEADER, value);
        let mut builder = reqwest::Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT);
        // A proxy cannot reach this machine's own loopback address on our
        // behalf, so routing a local Bazarr through one only breaks requests.
        if base_url.is_loopback() {
            builder = builder.no_proxy();
        }
        // Loading the system's CA certificates is most of the cost of building
        // a client. Trusting none is safe here because no connection uses TLS:
        // redirects, which could lead to an `https` URL, are not followed.
        if !may_use_tls(&base_url) {
            builder = builder.tls_certs_only([]);
        }
        Ok(Self {
            http: builder.build().map_err(|error| http_error(error, None))?,
            base_url,
            api_key: None,
            timeout,
            transfer_timeout,
        })
    }

    /// Starts the reqwest request for `method` and `target`, with its query
    /// and body, and names the time limit it runs under.
    fn prepare(
        &self,
        method: Method,
        target: Target,
    ) -> Result<(reqwest::RequestBuilder, TimeoutKind)> {
        match target {
            Target::Call { path, query, body } => {
                let endpoint = self.base_url.endpoint(path)?;
                let builder = self.http.request(method, endpoint).query(&query);
                Ok(if let Body::Multipart { field, upload } = body {
                    let (filename, file, size) = upload.into_parts();
                    let stream = reqwest::Body::from(tokio::fs::File::from_std(file));
                    let part = reqwest::multipart::Part::stream_with_length(stream, size)
                        .file_name(filename);
                    (
                        builder
                            .multipart(reqwest::multipart::Form::new().part(field, part))
                            .timeout(self.transfer_timeout),
                        TimeoutKind::Transfer,
                    )
                } else {
                    (builder.timeout(self.timeout), TimeoutKind::Request)
                })
            }
            Target::Raw { path, query, body } => {
                let segments: Vec<&str> = path.iter().map(String::as_str).collect();
                let mut endpoint = self.base_url.endpoint(&segments)?;
                endpoint.set_query(query.as_deref());
                let builder = self.http.request(method, endpoint).timeout(self.timeout);
                let builder = match body {
                    RawBody::None => builder,
                    RawBody::Form(form) => builder
                        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                        .body(form),
                    RawBody::Json(json) => {
                        builder.header(CONTENT_TYPE, "application/json").body(json)
                    }
                };
                Ok((builder, TimeoutKind::Request))
            }
        }
    }
}

/// Reports whether a request to `base_url` may open a TLS connection, either
/// to the server or to a proxy in front of it.
fn may_use_tls(base_url: &BaseUrl) -> bool {
    base_url.is_https() || (!base_url.is_loopback() && http_proxy_may_be_set())
}

/// Reports whether reqwest may find a proxy for an `http` URL.
///
/// It reads these variables everywhere. On macOS and Windows it also reads the
/// system's proxy settings, which this does not look up, so a proxy is always
/// possible there.
fn http_proxy_may_be_set() -> bool {
    cfg!(any(target_os = "macos", windows))
        || ["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}

impl Transport for HttpTransport {
    fn execute(
        &self,
        outgoing: Outgoing,
    ) -> Pin<Box<dyn Future<Output = Result<Incoming>> + Send + '_>> {
        Box::pin(async move {
            let Outgoing { method, target } = outgoing;
            let (mut builder, timeout_kind) = self.prepare(method.clone(), target)?;
            if let Some(api_key) = &self.api_key {
                builder = builder.header(API_KEY_HEADER, api_key.clone());
            }
            let failed = |error| transport_error(error, timeout_kind, method.clone());
            let res = builder.send().await.map_err(failed)?;
            let status = res.status();
            let url = res.url().clone();
            let retry_after = res
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|header| header.to_str().ok())
                .and_then(|header_value| parse_retry_after(header_value, SystemTime::now()));
            let location = res
                .headers()
                .get(reqwest::header::LOCATION)
                .map(|header| String::from_utf8_lossy(header.as_bytes()).into_owned());
            let body = if status.is_success() {
                res.bytes().await.map_err(failed)?
            } else {
                capped_body(res).await.map_err(failed)?
            };
            Ok(Incoming {
                status,
                url,
                retry_after,
                location,
                body,
            })
        })
    }
}

/// Parses the RFC 2822 form an HTTP-date `Retry-After` value takes.
const HTTP_DATE: jiff::fmt::rfc2822::DateTimeParser = jiff::fmt::rfc2822::DateTimeParser::new();

/// Parses a `Retry-After` value given as delta-seconds or as an HTTP-date.
///
/// A date already past `now` gives a zero delay.
pub(super) fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.trim().parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let date = HTTP_DATE.parse_timestamp(value.trim()).ok()?;
    let deadline = match u64::try_from(date.as_second()) {
        Ok(seconds) => SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))?,
        Err(_before_epoch) => SystemTime::UNIX_EPOCH,
    };
    Some(deadline.duration_since(now).unwrap_or_default())
}

/// Reads at most one byte past [`MAX_ERROR_BODY_BYTES`] of an error body, so
/// the client can tell it was cut without the rest ever being buffered.
async fn capped_body(mut res: reqwest::Response) -> reqwest::Result<Bytes> {
    let limit = MAX_ERROR_BODY_BYTES.saturating_add(1);
    let mut body = Vec::new();
    while body.len() < limit {
        let Some(chunk) = res.chunk().await? else {
            break;
        };
        let take = limit.saturating_sub(body.len()).min(chunk.len());
        body.extend_from_slice(chunk.get(..take).unwrap_or_default());
    }
    Ok(Bytes::from(body))
}

/// Maps a reqwest failure to [`Error::Timeout`] when a time limit elapsed, and
/// to [`Error::Http`] otherwise.
///
/// A timeout while connecting is [`TimeoutKind::Connect`]; any other timeout
/// is `kind`, the limit the `method` request was sent under.
fn transport_error(error: reqwest::Error, kind: TimeoutKind, method: Method) -> Error {
    if error.is_timeout() {
        let kind = if error.is_connect() {
            TimeoutKind::Connect
        } else {
            kind
        };
        return Error::Timeout { kind, method };
    }
    http_error(error, Some(method))
}

/// Wraps a reqwest failure as [`Error::Http`], naming its cause and
/// dropping the URL, which can carry credentials. `method` is the request's,
/// or `None` when building the client failed.
pub(crate) fn http_error(error: reqwest::Error, method: Option<Method>) -> Error {
    Error::Http(HttpError {
        method,
        cause: http_cause(&error),
        inner: error.without_url(),
    })
}

/// Classifies a reqwest failure by the kind of its cause.
fn http_cause(error: &reqwest::Error) -> HttpCause {
    if error.is_builder() {
        HttpCause::Builder
    } else if error.is_dns() {
        HttpCause::Dns
    } else if error.is_connect() {
        connect_cause(error)
    } else if error.is_body() || error.is_decode() {
        HttpCause::Body
    } else {
        HttpCause::Other
    }
}

/// Walks the source chain of a connect failure.
///
/// A TLS failure arrives as an `InvalidData` I/O error, which the HTTP stack
/// may wrap in a second I/O error.
fn connect_cause(error: &reqwest::Error) -> HttpCause {
    let mut cause = std::error::Error::source(error);
    while let Some(current) = cause {
        if let Some(io) = current.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::ConnectionRefused {
                return HttpCause::Refused;
            }
            let wrapped_kind = io
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<std::io::Error>())
                .map(std::io::Error::kind);
            if io.kind() == std::io::ErrorKind::InvalidData
                || wrapped_kind == Some(std::io::ErrorKind::InvalidData)
            {
                return HttpCause::Tls;
            }
        }
        cause = current.source();
    }
    HttpCause::Connect
}
