use super::http::is_write;
use super::{ApiError, ConfigError, DeserializationError, Endpoint, HttpError, TimeoutKind};
use crate::models::JobId;
use reqwest::Method;
use std::borrow::Cow;
use std::time::Duration;
use thiserror::Error;

/// Words [`Error::Redirected`], naming the target origin when there is one.
fn display_redirected(status: u16, location: Option<&str>) -> String {
    match location {
        Some(origin) => {
            format!("Bazarr answered with a redirect ({status} to {origin}); check base_url")
        }
        None => format!("Bazarr answered with a redirect ({status}); check base_url"),
    }
}

/// Describes failures while configuring, validating input for, or
/// communicating with Bazarr.
///
/// A variant's [`Display`](std::fmt::Display) either includes its inner error or
/// exposes it as [`source`](std::error::Error::source), never both, so a chain
/// printer such as `anyhow`'s `{:#}` prints each cause once.
///
/// [`Error::public_message`] gives text that is safe to show to a user or an
/// agent. Callers that write should check [`Error::outcome_unknown`] before
/// retrying.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
///
/// # Examples
///
/// ```
/// use bazarr_core::Error;
///
/// let error = Error::NotFound { kind: "backup", id: "nightly.zip".to_owned() };
/// assert!(error.is_not_found());
/// assert!(!error.outcome_unknown());
/// assert_eq!(error.public_message(), "backup nightly.zip not found");
/// ```
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// Reports a connection, TLS, DNS, request-building or body-read failure.
    #[error("HTTP transport error")]
    Http(#[source] HttpError),

    /// Reports that a time limit elapsed before Bazarr answered.
    #[error("the {kind} timeout elapsed before Bazarr answered")]
    Timeout {
        /// Names the limit that elapsed.
        kind: TimeoutKind,
        /// Contains the request's HTTP method.
        method: Method,
    },

    /// Reports a 3xx response, which the client never follows.
    ///
    /// Following it would forward the API key header to the redirect target.
    /// A redirect usually means the base URL is wrong, or a reverse proxy or
    /// authentication gateway answered instead of Bazarr.
    #[error("{}", display_redirected(*status, location.as_deref()))]
    Redirected {
        /// Contains the HTTP redirect status code.
        status: u16,
        /// Contains the scheme, host and port of the `Location` target, or
        /// `None` when the header is missing or does not name an origin. Its
        /// path, query and userinfo are dropped because they can carry secrets.
        location: Option<String>,
    },

    /// Reports an HTTP 401 response.
    #[error("Bazarr rejected the API key (401)")]
    Authentication,

    /// Reports an HTTP 403 response.
    #[error("Bazarr refused access to this request (403)")]
    Forbidden,

    /// Reports that the addressed resource does not exist.
    #[error("{kind} {id} not found")]
    NotFound {
        /// Names the kind of resource, such as `backup`.
        kind: &'static str,
        /// Contains the identifier the operation was called with.
        id: String,
    },

    /// Reports that Bazarr did not delete a job, because the job is not
    /// waiting in its pending queue.
    #[error("job {id} is not pending or does not exist")]
    JobNotPending {
        /// Identifies the job.
        id: JobId,
    },

    /// Reports a non-success response not covered by another variant.
    #[error(transparent)]
    Api(ApiError),

    /// Reports an HTTP 429 response and its retry delay.
    #[error("Bazarr rate limited the request; retry after {}s", retry_after.as_secs())]
    RateLimited {
        /// Contains the delay before retrying: the `Retry-After` value, or
        /// 60 seconds when the header is missing.
        retry_after: Duration,
    },

    /// Reports caller input rejected before any request is built.
    #[error("invalid {field}: {message}")]
    InvalidInput {
        /// Names the rejected input.
        field: &'static str,
        /// Says what is wrong with it.
        message: Cow<'static, str>,
    },

    /// Reports a success response whose body does not decode as the
    /// endpoint's response type.
    #[error("could not decode the Bazarr response from {endpoint}")]
    Deserialization {
        /// Names the route, such as `GET /api/series`.
        endpoint: Endpoint,
        /// Contains the decoder failure without values from the body.
        #[source]
        source: DeserializationError,
    },

    /// Reports invalid or conflicting configuration.
    #[error("configuration error: {0}")]
    Config(ConfigError),

    /// Reports a local I/O failure that no other variant describes.
    #[error("I/O error")]
    Io(#[from] std::io::Error),

    /// Reports that no configuration source supplied an API key.
    #[error(
        "no API key configured; set BAZARR_API_KEY, BAZARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    MissingApiKey,
}

const _: fn() = || {
    fn assert<T: Send + Sync + 'static>() {}
    assert::<Error>();
};

impl Error {
    /// Builds an [`Error::InvalidInput`] for `field`.
    pub(crate) fn invalid_input(
        field: &'static str,
        message: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self::InvalidInput {
            field,
            message: message.into(),
        }
    }

    /// Returns `true` when Bazarr reported that the addressed resource does not exist.
    ///
    /// Matches [`Error::NotFound`] and an HTTP 404 [`Error::Api`].
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Error;
    ///
    /// assert!(Error::NotFound { kind: "backup", id: "a.zip".to_owned() }.is_not_found());
    /// assert!(!Error::Authentication.is_not_found());
    /// ```
    #[must_use]
    pub fn is_not_found(&self) -> bool {
        match self {
            Self::NotFound { .. } => true,
            Self::Api(api) => api.status() == 404,
            Self::Http(_)
            | Self::Timeout { .. }
            | Self::Redirected { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::JobNotPending { .. }
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey => false,
        }
    }

    /// Returns `true` when a write failed but may have taken effect in Bazarr.
    ///
    /// That covers a transport failure after the request was sent, a request
    /// or transfer timeout, a 502 or 504 from a proxy in front of Bazarr, and
    /// a success body that did not decode. It is `false` for every read,
    /// which changes nothing and can be sent again.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::{Error, Method, error::TimeoutKind};
    ///
    /// let timeout = |kind, method| Error::Timeout { kind, method };
    /// assert!(timeout(TimeoutKind::Request, Method::POST).outcome_unknown());
    /// assert!(!timeout(TimeoutKind::Connect, Method::POST).outcome_unknown());
    /// assert!(!timeout(TimeoutKind::Request, Method::GET).outcome_unknown());
    /// ```
    #[must_use]
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Http(error) => error.outcome_unknown(),
            Self::Timeout { kind, method } => is_write(method) && *kind != TimeoutKind::Connect,
            Self::Api(api) => api.outcome_unknown(),
            Self::Deserialization { endpoint, .. } => is_write(endpoint.method()),
            Self::Redirected { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::NotFound { .. }
            | Self::JobNotPending { .. }
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey => false,
        }
    }

    /// Returns one line that is safe to show to a user or an agent.
    ///
    /// It keeps the kind of cause (connection refused, timeout, TLS, DNS,
    /// 401, 403, 404, 429) and never contains a URL, a redirect target, a
    /// response body, decoder text, or the API key. For [`Error::Api`] it
    /// names only the status; [`ApiError::message`] holds Bazarr's own text.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Error;
    ///
    /// let error = Error::Redirected {
    ///     status: 302,
    ///     location: Some("https://sso.example".to_owned()),
    /// };
    /// assert!(!error.public_message().contains("sso.example"));
    /// ```
    #[must_use]
    pub fn public_message(&self) -> Cow<'_, str> {
        match self {
            Self::Http(error) => Cow::Owned(format!("Bazarr request failed: {}", error.cause)),
            Self::Redirected { status, .. } => Cow::Owned(display_redirected(*status, None)),
            Self::Api(api) => Cow::Owned(format!(
                "Bazarr rejected the request (HTTP {})",
                api.status()
            )),
            Self::Io(error) => Cow::Owned(format!("I/O error: {}", error.kind())),
            Self::Timeout { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::NotFound { .. }
            | Self::JobNotPending { .. }
            | Self::RateLimited { .. }
            | Self::InvalidInput { .. }
            | Self::Deserialization { .. }
            | Self::Config(_)
            | Self::MissingApiKey => Cow::Owned(self.to_string()),
        }
    }
}

/// Represents the result of an operation performed by this crate.
pub type Result<T> = std::result::Result<T, Error>;
