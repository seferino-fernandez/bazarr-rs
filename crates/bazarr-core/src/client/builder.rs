use super::BazarrClient;
use crate::Result;
use crate::base_url::BaseUrl;
use crate::config::HttpConfig;
use crate::error::{ConfigError, Error};
use crate::transport::{HttpSettings, HttpTransport};
use secrecy::{ExposeSecret, SecretString};
use std::fmt;
use std::time::Duration;

/// Configures and builds a [`BazarrClient`].
///
/// Start one with [`BazarrClient::builder`]. Only the API key is required:
/// the base URL defaults to `http://localhost:6767` and the timeouts to
/// those of [`HttpConfig::default`].
///
/// # Examples
///
/// ```
/// use bazarr_core::{BazarrClient, Error};
///
/// assert!(matches!(BazarrClient::builder().build(), Err(Error::MissingApiKey)));
/// ```
#[must_use = "a builder does nothing until `build` is called"]
pub struct BazarrClientBuilder {
    base_url: BaseUrl,
    api_key: Option<SecretString>,
    timeout: Duration,
    transfer_timeout: Duration,
    http_client: Option<reqwest::Client>,
}

impl Default for BazarrClientBuilder {
    fn default() -> Self {
        let http = HttpConfig::default();
        Self {
            base_url: BaseUrl::default(),
            api_key: None,
            timeout: http.timeout,
            transfer_timeout: http.transfer_timeout,
            http_client: None,
        }
    }
}

impl fmt::Debug for BazarrClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BazarrClientBuilder")
            .field("base_url", &self.base_url.as_str())
            .field("api_key", &self.api_key.as_ref().map(|_key| "[REDACTED]"))
            .field("timeout", &self.timeout)
            .field("transfer_timeout", &self.transfer_timeout)
            .field("http_client", &self.http_client.is_some())
            .finish()
    }
}

impl BazarrClientBuilder {
    /// Sets the server to send requests to.
    ///
    /// Request paths are appended after `base_url`'s path prefix.
    pub fn base_url(mut self, base_url: BaseUrl) -> Self {
        self.base_url = base_url;
        self
    }

    /// Sets the API key, sent as the `X-API-KEY` header on every request.
    pub fn api_key(mut self, api_key: SecretString) -> Self {
        self.api_key = Some(api_key);
        self
    }

    /// Sets the limit on each request other than a subtitle upload.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the limit on a subtitle upload, which can take longer than an
    /// ordinary request.
    pub fn transfer_timeout(mut self, transfer_timeout: Duration) -> Self {
        self.transfer_timeout = transfer_timeout;
        self
    }

    /// Sends requests through `http_client` instead of a client this builder
    /// makes.
    ///
    /// The API key is then added to each request as a sensitive header, since
    /// a client built elsewhere cannot be given a default header. The
    /// supplied client must not follow redirects: a followed redirect sends
    /// the API key header on to the redirect target, which may be another
    /// host. Build it with
    /// [`reqwest::ClientBuilder::redirect`] using
    /// [`reqwest::redirect::Policy::none`]; a
    /// 3xx response then becomes [`Error::Redirected`]. Its own proxy, TLS
    /// and connect-timeout settings apply as configured.
    pub fn http_client(mut self, http_client: reqwest::Client) -> Self {
        self.http_client = Some(http_client);
        self
    }

    /// Builds the client.
    ///
    /// Without [`http_client`](Self::http_client), the client makes its own
    /// reqwest client: it never follows a redirect, because the API key header
    /// would be forwarded to the redirect target, so a 3xx response becomes
    /// [`Error::Redirected`]; it limits opening a connection to 10 seconds;
    /// and it ignores proxy settings when the base URL's host is `localhost`
    /// or a loopback IP address. It loads the system's CA certificates only
    /// when it may need them: for an `https` base URL, or when a proxy may
    /// apply.
    ///
    /// # Errors
    ///
    /// Returns [`Error::MissingApiKey`] when no API key was set.
    /// Returns [`Error::Config`] with [`ConfigError::BlankApiKey`] when the
    /// key is empty or only whitespace, and with
    /// [`ConfigError::InvalidApiKeyHeader`] when it is not a valid HTTP header
    /// value.
    /// Returns [`Error::Http`] when the HTTP client cannot be built.
    pub fn build(self) -> Result<BazarrClient> {
        let api_key = self.api_key.ok_or(Error::MissingApiKey)?;
        if api_key.expose_secret().trim().is_empty() {
            return Err(Error::Config(ConfigError::BlankApiKey {
                source: "the client builder".to_owned(),
            }));
        }
        let transport = HttpTransport::new(HttpSettings {
            base_url: self.base_url.clone(),
            api_key: &api_key,
            timeout: self.timeout,
            transfer_timeout: self.transfer_timeout,
            http: self.http_client,
        })?;
        Ok(BazarrClient::from_transport(
            Box::new(transport),
            self.base_url,
            Some(api_key),
        ))
    }
}
