use crate::Result;
use crate::client::Logs;
use serde::Deserialize;
use serde::Serialize;

/// Describes one application-log entry returned by `GET /api/system/logs`.
///
/// This payload appears inside a `{"data": ...}` envelope. Entries are newest first, and
/// multiline tracebacks are merged into the preceding entry's `exception`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SystemLogEntry {
    /// Records the log line timestamp.
    pub timestamp: Option<String>,
    /// Reports the log level, such as `INFO`, `WARNING`, or `ERROR`.
    ///
    /// Bazarr names this field `type` on the wire.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Contains the log message.
    pub message: Option<String>,
    /// Contains a merged multiline traceback, or [`Option::None`] when none exists.
    pub exception: Option<String>,
}

impl Logs<'_> {
    /// Fetches recent Bazarr application log entries in newest-first order.
    ///
    /// Sends `GET /api/system/logs` and unwraps the `data` envelope.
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
    pub async fn list(self) -> Result<Vec<SystemLogEntry>> {
        self.client.send(build::system_logs()).await
    }

    /// Rotates Bazarr's logs and clears the current log file.
    ///
    /// Sends `DELETE /api/system/logs` without parameters.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have cleared the logs;
    /// inspect them before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have rotated and cleared the log file.
    pub async fn clear(self) -> Result<()> {
        self.client.send(build::system_logs_clear()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::SystemLogEntry;
    use reqwest::Method;

    pub(crate) fn system_logs() -> Call<Vec<SystemLogEntry>> {
        Call::envelope(Method::GET, &["api", "system", "logs"])
    }

    pub(crate) fn system_logs_clear() -> Call<()> {
        Call::empty(Method::DELETE, &["api", "system", "logs"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_system_logs_with_a_null_exception() {
        let logs = decode(&build::system_logs(), "system_logs");
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].kind.as_deref(), Some("INFO"));
        assert!(logs[0].exception.is_none());
        assert_eq!(logs[1].exception.as_deref(), Some("Traceback...\n  line 1"));
    }
}
