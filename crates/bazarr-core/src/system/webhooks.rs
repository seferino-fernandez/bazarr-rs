use crate::Result;
use crate::client::Webhooks;
use crate::models::AsSent;
use serde::Deserialize;
use serde::Serialize;

/// Reports the outcome of `POST /api/system/webhooks/test`.
///
/// This payload appears inside a `{"data": ...}` envelope. Bazarr reports every expected
/// failure, such as a webhook that is not configured, rejected credentials, or
/// an unreachable target, as `success == false` with a message.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WebhookTestResult {
    /// Reports whether the test succeeded, which is true only when the webhook
    /// target answered HTTP 200.
    pub success: Option<bool>,
    /// Holds Bazarr's human-readable outcome of the test.
    pub message: Option<String>,
}

impl Webhooks<'_> {
    /// Tests the external webhook saved in Bazarr's settings, such as
    /// Autopulse.
    ///
    /// Sends `POST /api/system/webhooks/test` with no parameters and unwraps
    /// the `data` envelope. Bazarr always tests the saved webhook URL and
    /// credentials, and makes an outbound request to it that can take up to
    /// about 10 seconds. A result with `success == false` is a normal `Ok`
    /// outcome: the webhook is not configured or disabled, the credentials
    /// were rejected, the target was unreachable or timed out, and so on.
    /// Bazarr answers with HTTP 400 when the test itself raises; when that
    /// response carries a test-result body it is returned as `Ok` with
    /// `success == false` too.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response (including a 400 without a
    /// test-result body), and [`crate::Error::Deserialization`] if the response body does not
    /// decode. When [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have
    /// dispatched the test webhook.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have sent the test webhook to the external endpoint.
    pub async fn test(self) -> Result<AsSent<WebhookTestResult>> {
        self.client.send(build::system_webhook_test()).await
    }
}

/// Builds the request value behind each [`BazarrClient`](crate::BazarrClient) endpoint method.
///
/// Every function here is pure: it encodes its arguments into a [`Call`](crate::call::Call)
/// and performs no I/O, so the endpoint's exact wire shape can be checked
/// without a server.
pub(crate) mod build {
    use crate::call::Call;
    use crate::models::{AsSent, WebhookTestResult};
    use reqwest::Method;
    use reqwest::StatusCode;

    /// Bazarr answers `400` when the test itself raises; a `400` that still
    /// carries a test-result envelope decodes as a failed test.
    pub(crate) fn system_webhook_test() -> Call<AsSent<WebhookTestResult>> {
        Call::envelope(Method::POST, &["api", "system", "webhooks", "test"])
            .decode_status(StatusCode::BAD_REQUEST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::*;

    #[test]
    fn decodes_webhook_test_results() {
        let ok = decode(&build::system_webhook_test(), "webhook_test_success");
        assert_eq!(ok.success, Some(true));
        assert_eq!(
            ok.message.as_deref(),
            Some("External webhook connection successful")
        );

        let failed = decode(&build::system_webhook_test(), "webhook_test_failed");
        assert_eq!(failed.success, Some(false));

        // The body Bazarr sends with its 400 when the test itself raises.
        let raised = decode(&build::system_webhook_test(), "webhook_test_raised");
        assert_eq!(raised.success, Some(false));
        assert_eq!(
            raised.message.as_deref(),
            Some("Failed to test webhook: boom")
        );
    }
}
