//! The resolved settings a client is built from.

use crate::base_url::BaseUrl;
use secrecy::SecretString;
use std::time::Duration;

/// Configures a Bazarr API client and its HTTP transport.
///
/// # Examples
///
/// ```
/// use bazarr_core::SecretString;
/// use bazarr_core::config::Config;
/// use std::time::Duration;
///
/// let config = Config {
///     api_key: Some(SecretString::from("example-key")),
///     ..Config::default()
/// };
///
/// assert_eq!(config.base_url.as_str(), "http://localhost:6767/");
/// assert_eq!(config.http.timeout, Duration::from_secs(30));
/// assert_eq!(config.http.transfer_timeout, Duration::from_secs(300));
/// ```
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Selects the Bazarr server; defaults to `http://localhost:6767`.
    pub base_url: BaseUrl,
    /// Supplies the API key sent in the `X-Api-Key` header.
    pub api_key: Option<SecretString>,
    /// Controls log filtering.
    pub log: LogConfig,
    /// Controls HTTP transport timeouts.
    pub http: HttpConfig,
}

/// Configures the tracing level used by a consuming application.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogConfig {
    /// Contains a level filter such as `trace`, `debug`, `info`, `warn`, or
    /// `error`, exactly as configured and not yet validated.
    ///
    /// `None` when nothing sets a level; each consuming application then
    /// applies its own default.
    pub level: Option<String>,
}

/// Configures how long HTTP requests may take.
///
/// Opening a connection is always limited to 10 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpConfig {
    /// Limits an entire request other than a subtitle upload; defaults to 30
    /// seconds.
    pub timeout: Duration,
    /// Limits a subtitle upload; defaults to 300 seconds.
    pub transfer_timeout: Duration,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            transfer_timeout: Duration::from_mins(5),
        }
    }
}
