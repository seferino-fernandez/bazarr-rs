use reqwest::Method;
use std::fmt;

/// Reports whether a `method` request can change something in Bazarr.
pub(super) fn is_write(method: &Method) -> bool {
    !method.is_safe()
}

/// Names the time limit an [`Error::Timeout`](super::Error::Timeout) exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeoutKind {
    /// The limit on opening the connection; nothing reached Bazarr.
    Connect,
    /// The limit on a whole request.
    Request,
    /// The limit on a file transfer, such as a subtitle upload.
    Transfer,
}

impl fmt::Display for TimeoutKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Connect => "connect",
            Self::Request => "request",
            Self::Transfer => "transfer",
        })
    }
}

/// Names the cause of an [`HttpError`] without the transport's own types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HttpCause {
    /// Nothing listened on the target port.
    Refused,
    /// The host name did not resolve.
    Dns,
    /// The TLS handshake failed.
    Tls,
    /// The connection failed for another reason.
    Connect,
    /// The request could not be built, so it was never sent.
    Builder,
    /// The response body could not be read.
    Body,
    /// Any other failure after the request was sent.
    Other,
}

impl HttpCause {
    /// Returns true when the failure happened before any request was sent.
    fn before_send(self) -> bool {
        matches!(
            self,
            Self::Refused | Self::Dns | Self::Tls | Self::Connect | Self::Builder
        )
    }
}

impl fmt::Display for HttpCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "connection refused",
            Self::Dns => "DNS lookup failed",
            Self::Tls => "TLS handshake failed",
            Self::Connect => "connection failed",
            Self::Builder => "the request could not be built",
            Self::Body => "could not read the response body",
            Self::Other => "the request failed",
        })
    }
}

/// Describes a transport failure, with the request URL removed because it
/// can carry credentials.
///
/// Its [`Display`](fmt::Display) names only the kind of cause; the transport's
/// own error is reachable through [`source`](std::error::Error::source).
#[derive(Debug)]
pub struct HttpError {
    /// Holds the request's method, or `None` when building the client failed.
    pub(crate) method: Option<Method>,
    pub(crate) cause: HttpCause,
    pub(crate) inner: reqwest::Error,
}

impl HttpError {
    /// Returns true for a write that may have reached Bazarr.
    pub(super) fn outcome_unknown(&self) -> bool {
        self.method.as_ref().is_some_and(is_write) && !self.cause.before_send()
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cause.fmt(f)
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.inner)
    }
}
