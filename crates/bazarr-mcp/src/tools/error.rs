//! The one error type MCP tool bodies return.
//!
//! [`ToolError`] builds its text only from parts that are already safe to
//! show: the core error's public message, Bazarr's own validation text
//! (capped and redacted by the core client), and fixed next-step hints. It
//! never holds serializer text, a cause chain or a URL.

use std::fmt;

use bazarr_catalog::Failure;
use bazarr_core::Error;
use rmcp::model::{ContentBlock, IntoContents};

/// A tool-call failure, holding the text the model sees.
///
/// It renders as one text block. rmcp's `IntoCallToolResult` for
/// `Result<T, E>` flags the result `is_error: true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolError(String);

/// The most of Bazarr's validation text a tool error carries.
const MAX_UPSTREAM_MESSAGE_BYTES: usize = 1024;

/// The core error's public message, then Bazarr's validation text for an
/// API error, then a hint naming the next step.
impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        let mut message = error.public_message().into_owned();
        if let Error::Api(api) = &error {
            push_upstream_message(&mut message, api.message());
        }
        // Bazarr answers a failed backup delete with a 400 that core reads as
        // `NotFound`, so the hint names where a valid filename comes from.
        if let Error::NotFound { kind: "backup", .. } = error {
            message.push_str(
                ", or Bazarr could not delete it; use a filename from bazarr_list_system_backups",
            );
        } else if error.is_not_found() {
            message.push_str("; use the matching list tool to find valid ids");
        }
        if error.outcome_unknown() {
            message.push_str("; the request may have reached Bazarr; list before retrying");
        }
        Self(message)
    }
}

/// Appends `upstream`, cut to [`MAX_UPSTREAM_MESSAGE_BYTES`] and marked
/// with an ellipsis (`U+2026`) when cut, unless it is empty.
fn push_upstream_message(message: &mut String, upstream: &str) {
    let upstream = upstream.trim();
    if upstream.is_empty() {
        return;
    }
    message.push_str(": ");
    let cut = upstream.floor_char_boundary(MAX_UPSTREAM_MESSAGE_BYTES);
    message.push_str(upstream.get(..cut).unwrap_or_default());
    if cut < upstream.len() {
        message.push('…');
    }
}

/// An operation's failure: its own input message verbatim, or the
/// sanitised message of the core error.
impl From<Failure> for ToolError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Input(message) => Self(message.into_owned()),
            Failure::Bazarr(error) => Self::from(error),
        }
    }
}

/// A message a tool or helper words itself, used verbatim.
impl From<String> for ToolError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

/// The sanitised message, for callers that compare or forward the text.
impl From<ToolError> for String {
    fn from(error: ToolError) -> Self {
        error.0
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl IntoContents for ToolError {
    fn into_contents(self) -> Vec<ContentBlock> {
        vec![ContentBlock::text(self.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::ToolError;
    use bazarr_core::error::TimeoutKind;
    use bazarr_core::testing::{Canned, InMemory};
    use bazarr_core::{BaseUrl, BazarrClient, Config, Error, Method, SecretString};
    use reqwest::StatusCode;

    /// The text a tool shows for `error`.
    fn text(error: Error) -> String {
        ToolError::from(error).to_string()
    }

    /// The error a client gets when Bazarr answers a ping with `canned`.
    async fn ping_error(canned: Canned) -> Error {
        let upstream = InMemory::new();
        upstream.respond(Method::GET, "/api/system/ping", canned);
        upstream.client().system().ping().await.unwrap_err()
    }

    /// The error a client with `api_key` gets from `base_url`.
    async fn ping_at(base_url: &str, api_key: &str) -> Error {
        let client = BazarrClient::from_config(&Config {
            base_url: BaseUrl::parse(base_url).unwrap(),
            api_key: Some(SecretString::from(api_key)),
            ..Config::default()
        })
        .unwrap();
        client.system().ping().await.unwrap_err()
    }

    #[tokio::test]
    async fn a_refused_connection_says_so_without_the_url() {
        // A port that was just free and has no listener.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let message = text(ping_at(&format!("http://127.0.0.1:{port}"), "key").await);
        assert_eq!(message, "Bazarr request failed: connection refused");
    }

    #[tokio::test]
    async fn an_api_error_carries_bazarrs_validation_message() {
        let error = ping_error(Canned::status(
            StatusCode::BAD_REQUEST,
            r#"{"message":"Filename not provided"}"#,
        ))
        .await;
        assert_eq!(
            text(error),
            "Bazarr rejected the request (HTTP 400): Filename not provided"
        );
    }

    #[tokio::test]
    async fn a_secret_in_an_error_body_is_masked() {
        let message = text(
            ping_error(Canned::status(
                StatusCode::BAD_REQUEST,
                "bad request apikey=live-key-5e1f for /api",
            ))
            .await,
        );
        assert!(!message.contains("live-key-5e1f"), "key leaked: {message}");
        assert!(message.contains("apikey=********"), "got: {message}");
    }

    #[tokio::test]
    async fn bazarrs_message_is_cut_to_one_kibibyte() {
        let error = ping_error(Canned::status(
            StatusCode::BAD_REQUEST,
            format!("{}é{}", "x".repeat(1023), "y".repeat(4000)),
        ))
        .await;
        let message = text(error);
        let (_, upstream) = message.split_once("): ").unwrap();
        assert_eq!(upstream, format!("{}…", "x".repeat(1023)));
    }

    #[tokio::test]
    async fn a_decode_failure_names_no_serde_position_or_value() {
        let error = ping_error(Canned::json(&serde_json::json!({ "status": 12345 }))).await;
        assert!(matches!(error, Error::Deserialization { .. }), "{error:?}");
        let message = text(error);
        assert_eq!(
            message,
            "could not decode the Bazarr response from GET /api/system/ping"
        );
    }

    #[tokio::test]
    async fn a_not_found_points_at_the_list_tools() {
        let message = text(ping_error(Canned::status(StatusCode::NOT_FOUND, "")).await);
        assert!(
            message.ends_with("; use the matching list tool to find valid ids"),
            "got: {message}"
        );
    }

    #[test]
    fn a_missing_backup_points_at_the_backup_list() {
        let message = text(Error::NotFound {
            kind: "backup",
            id: "nightly.zip".to_owned(),
        });
        assert_eq!(
            message,
            "backup nightly.zip not found, or Bazarr could not delete it; \
             use a filename from bazarr_list_system_backups"
        );
    }

    #[test]
    fn an_unknown_outcome_says_to_list_before_retrying() {
        let message = text(Error::Timeout {
            kind: TimeoutKind::Request,
        });
        assert_eq!(
            message,
            "the request timeout elapsed before Bazarr answered; the request may have reached \
             Bazarr; list before retrying"
        );
    }

    #[test]
    fn a_redirect_names_no_target() {
        let message = text(Error::Redirected {
            status: 302,
            location: Some("http://sso.example".to_owned()),
        });
        assert!(!message.contains("sso.example"), "got: {message}");
    }
}
