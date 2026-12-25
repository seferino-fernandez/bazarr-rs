use crate::Result;
use crate::client::System;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one cached release from `GET /api/system/releases`.
///
/// This payload appears inside a `{"data": ...}` envelope.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemRelease {
    /// Lists release-note lines after Bazarr removes bullets and the first line.
    pub body: Option<Vec<String>>,
    /// Names the release, such as `"v1.6.0"`.
    pub name: Option<String>,
    /// Records the release date in `"YYYY-MM-DD"` format.
    ///
    /// Bazarr produces it from the first 10 characters of the source timestamp.
    pub date: Option<String>,
    /// Indicates whether the release is a prerelease.
    pub prerelease: Option<bool>,
    /// Indicates whether the release matches the running Bazarr version.
    pub current: Option<bool>,
}

impl System<'_> {
    /// Fetches Bazarr's cached release changelog.
    ///
    /// Sends `GET /api/system/releases` and unwraps the `data` envelope.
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
    pub async fn releases(self) -> Result<Vec<AsSent<SystemRelease>>> {
        self.client.send(build::system_releases()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, SystemRelease};
    use reqwest::Method;

    pub(crate) fn system_releases() -> Call<Vec<AsSent<SystemRelease>>> {
        Call::envelope(Method::GET, &["api", "system", "releases"])
    }
}
