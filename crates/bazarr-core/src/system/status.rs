use crate::Result;
use crate::client::System;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes the server status returned by `GET /api/system/status`.
///
/// This payload appears inside a `{"data": ...}` envelope.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemStatus {
    /// Identifies the Bazarr application version.
    pub bazarr_version: Option<String>,
    /// Identifies the Bazarr package or distribution version.
    pub package_version: Option<String>,
    /// Identifies the connected Sonarr version, or its placeholder when unset.
    pub sonarr_version: Option<String>,
    /// Identifies the connected Radarr version, or its placeholder when unset.
    pub radarr_version: Option<String>,
    /// Describes the host operating system.
    pub operating_system: Option<String>,
    /// Identifies the Python runtime version powering Bazarr.
    pub python_version: Option<String>,
    /// Identifies the database engine and version.
    pub database_engine: Option<String>,
    /// Identifies the applied database migration version.
    pub database_migration: Option<String>,
    /// Locates the Bazarr installation directory.
    pub bazarr_directory: Option<String>,
    /// Locates the Bazarr configuration directory.
    pub bazarr_config_directory: Option<String>,
    /// Records the process start time as fractional Unix epoch seconds.
    pub start_time: Option<f64>,
    /// Identifies the server timezone.
    pub timezone: Option<String>,
    /// Reports the visible CPU core count, or [`Option::None`] when undetermined.
    pub cpu_cores: Option<u32>,
}

impl System<'_> {
    /// Fetches Bazarr's current server status.
    ///
    /// Sends `GET /api/system/status` and unwraps the `data` envelope.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use bazarr_core::{BazarrClient, SecretString};
    ///
    /// # #[tokio::main]
    /// # async fn main() -> Result<(), bazarr_core::Error> {
    /// let client = BazarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let status = client.system().status().await?;
    /// if let Some(version) = &status.bazarr_version {
    ///     println!("Bazarr {version}");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn status(self) -> Result<AsSent<SystemStatus>> {
        self.client.send(build::system_status()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, SystemStatus};
    use reqwest::Method;

    pub(crate) fn system_status() -> Call<AsSent<SystemStatus>> {
        Call::envelope(Method::GET, &["api", "system", "status"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_status() {
        let status = decode(&build::system_status(), "system_status");
        assert_eq!(status.bazarr_version.as_deref(), Some("v1.6.0"));
        assert_eq!(status.python_version.as_deref(), Some("3.11.0"));
        assert_eq!(status.cpu_cores, Some(4));
        assert!((status.start_time.unwrap() - 1_620_000_000.123).abs() < f64::EPSILON);
    }
}
