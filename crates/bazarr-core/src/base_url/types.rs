use crate::error::{ConfigError, Error};
use reqwest::Url;

/// Holds a validated Bazarr base URL.
///
/// The URL is `http` or `https`, has no userinfo, query or fragment, and has
/// its trailing slashes removed. Its path is kept as a prefix, so requests to
/// a base of `http://host/bazarr` go to `/bazarr/api/...`.
///
/// # Examples
///
/// ```
/// use bazarr_core::{BaseUrl, error::ConfigError};
///
/// let base = BaseUrl::parse("http://bazarr.lan:6767/bazarr/")?;
/// assert_eq!(base.as_str(), "http://bazarr.lan:6767/bazarr");
/// assert!(matches!(
///     BaseUrl::parse("http://user:pass@bazarr.lan"),
///     Err(ConfigError::InvalidBaseUrl { .. })
/// ));
/// # Ok::<(), ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrl(Url);

impl BaseUrl {
    /// Parses and validates a base URL.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidBaseUrl`] when `input` is not a URL, is
    /// not an `http` or `https` URL that can host API routes, or has
    /// userinfo, a query or a fragment. The error never quotes `input`.
    pub fn parse(input: &str) -> Result<Self, ConfigError> {
        let invalid = |reason| ConfigError::InvalidBaseUrl { reason };
        let mut url = Url::parse(input).map_err(|_error| invalid("is not a valid URL"))?;
        if url.cannot_be_a_base() || !matches!(url.scheme(), "http" | "https") {
            return Err(invalid("must be an http or https URL"));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(invalid("must not contain a username or password"));
        }
        if url.query().is_some() {
            return Err(invalid("must not contain a query"));
        }
        if url.fragment().is_some() {
            return Err(invalid("must not contain a fragment"));
        }
        let path = url.path().trim_end_matches('/').to_owned();
        url.set_path(&path);
        Ok(Self(url))
    }

    /// Returns the URL text, such as `http://host/bazarr`.
    ///
    /// A base without a path prefix keeps the root `/`.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Returns the URL for an endpoint's path segments, appended after the
    /// base's path prefix with each segment percent-encoded.
    ///
    /// A `.` or `..` segment is rejected because it would address a path
    /// outside the endpoint. So is a tab or line break, which the URL parser
    /// drops, turning `.\t.` into `..`.
    pub(crate) fn endpoint(&self, segments: &[&str]) -> crate::Result<Url> {
        if segments
            .iter()
            .any(|segment| matches!(*segment, "." | "..") || segment.contains(['\t', '\n', '\r']))
        {
            return Err(Error::invalid_input(
                "path",
                "a path segment must not be `.` or `..`, or contain a tab or line break",
            ));
        }
        let mut url = self.0.clone();
        url.path_segments_mut()
            .map_err(|()| {
                Error::Config(ConfigError::InvalidBaseUrl {
                    reason: "must be an http or https URL",
                })
            })?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    /// Reports whether the scheme is `https`.
    pub(crate) fn is_https(&self) -> bool {
        self.0.scheme() == "https"
    }

    /// Reports whether the host is `localhost` or a loopback IP address.
    pub(crate) fn is_loopback(&self) -> bool {
        let Some(host) = self.0.host_str() else {
            return false;
        };
        if host == "localhost" {
            return true;
        }
        let ip = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        ip.parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
    }
}

/// Addresses Bazarr on its default port on this machine.
impl Default for BaseUrl {
    fn default() -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a constant URL that the tests parse; it cannot fail at run time"
        )]
        Self::parse("http://localhost:6767").expect("the default base URL is valid")
    }
}
