use crate::Result;
use crate::client::System;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Reports server liveness from `GET /api/system/ping`.
///
/// The endpoint returns a bare object without a `{"data": ...}` envelope and does not
/// require upstream authentication. Bazarr returns `{"status":"OK"}`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Ping {
    /// Reports the fixed status string `"OK"`.
    pub status: Option<String>,
}

impl System<'_> {
    /// Checks whether the Bazarr server is reachable.
    ///
    /// Sends `GET /api/system/ping`, an unauthenticated endpoint that returns
    /// the bare object `{"status":"OK"}`. The client still sends `X-API-KEY`,
    /// which this endpoint ignores.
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
    pub async fn ping(self) -> Result<AsSent<Ping>> {
        self.client.send(build::system_ping()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, Ping};
    use reqwest::Method;

    pub(crate) fn system_ping() -> Call<AsSent<Ping>> {
        Call::bare(Method::GET, &["api", "system", "ping"])
    }
}
