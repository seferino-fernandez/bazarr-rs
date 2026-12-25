use crate::Result;
use crate::client::System;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Describes one health issue returned by `GET /api/system/health`.
///
/// This payload appears inside a `{"data": ...}` envelope. Both fields are always present;
/// the response list is empty when the server reports no problems.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemHealthIssue {
    /// Identifies the affected root-folder path or language-profile name.
    pub object: Option<String>,
    /// Describes the problem for display.
    pub issue: Option<String>,
}

impl System<'_> {
    /// Fetches Bazarr's current health issues.
    ///
    /// Sends `GET /api/system/health` and unwraps the `data` envelope. An empty
    /// list means Bazarr reports no problems.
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
    pub async fn health(self) -> Result<Vec<AsSent<SystemHealthIssue>>> {
        self.client.send(build::system_health()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, SystemHealthIssue};
    use reqwest::Method;

    pub(crate) fn system_health() -> Call<Vec<AsSent<SystemHealthIssue>>> {
        Call::envelope(Method::GET, &["api", "system", "health"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_health() {
        let issues = decode(&build::system_health(), "system_health");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].object.as_deref(), Some("/tv/Show"));
        assert_eq!(
            issues[0].issue.as_deref(),
            Some("Sonarr root folder not accessible")
        );
    }
}
