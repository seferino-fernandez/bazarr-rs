use crate::Result;
use crate::client::System;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Collects user-interface badge counts from `GET /api/badges`.
///
/// Bazarr returns a bare, flat object without a `{"data": ...}` envelope.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Badges {
    /// Counts missing episode subtitles.
    pub episodes: Option<u32>,
    /// Counts missing movie subtitles.
    pub movies: Option<u32>,
    /// Counts throttled providers.
    pub providers: Option<u32>,
    /// Counts health issues under Bazarr's `status` field name.
    pub status: Option<u32>,
    /// Reports the Sonarr `SignalR` state as `"LIVE"`, `""`, or `"DOWN"`.
    pub sonarr_signalr: Option<String>,
    /// Reports the Radarr `SignalR` state as `"LIVE"`, `""`, or `"DOWN"`.
    pub radarr_signalr: Option<String>,
    /// Counts active announcements.
    pub announcements: Option<u32>,
}

impl System<'_> {
    /// Fetches the counts displayed by Bazarr's user-interface badges.
    ///
    /// Sends `GET /api/badges`, which returns a bare object without a `data`
    /// envelope.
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
    pub async fn badges(self) -> Result<AsSent<Badges>> {
        self.client.send(build::badges()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, Badges};
    use reqwest::Method;

    pub(crate) fn badges() -> Call<AsSent<Badges>> {
        Call::bare(Method::GET, &["api", "badges"])
    }
}
