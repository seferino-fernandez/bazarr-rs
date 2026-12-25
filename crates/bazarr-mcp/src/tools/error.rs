//! The one error type MCP tool bodies return.
//!
//! [`ToolError`] builds its text only from parts that are already safe to
//! show: the core error's public message, Bazarr's own text (capped and with
//! the API key masked by the core client), and fixed next-step hints. It never
//! holds serializer text or a cause chain.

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

/// The most of Bazarr's text a tool error carries.
const MAX_UPSTREAM_MESSAGE_BYTES: usize = 1024;

impl ToolError {
    /// The error of a failed call. A 404 sends the model to the list tools only
    /// when `names_an_id` says the arguments held an id that can be wrong.
    pub(super) fn of_call(failure: Failure, names_an_id: bool) -> Self {
        let wrong_id =
            names_an_id && matches!(&failure, Failure::Bazarr(error) if error.is_not_found());
        let mut error = Self::from(failure);
        if wrong_id {
            error
                .0
                .push_str("; use the matching list tool to find valid ids");
        }
        error
    }
}

/// The core error's public message, then Bazarr's own text when it refused the
/// request, then a hint naming the next step.
impl From<Error> for ToolError {
    fn from(error: Error) -> Self {
        let mut message = error.public_message().into_owned();
        if let Some(response) = error.response() {
            push_upstream_message(&mut message, response.message());
        }
        // Bazarr's text for these two names another cause.
        if let Error::BackupNotDeleted { .. } = error {
            message = format!("{message}; {error}; use a filename from bazarr_list_system_backups");
        }
        if let Error::JobNotPending { .. } = error {
            message = format!("{message}; {error}; use a pending job from bazarr_list_system_jobs");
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
    if upstream.trim().is_empty() {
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
    use std::assert_matches;

    use super::ToolError;
    use bazarr_core::error::TimeoutKind;
    use bazarr_core::models::JobId;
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
        assert_matches!(error, Error::Deserialization { .. });
        let message = text(error);
        assert_eq!(
            message,
            "could not decode the Bazarr response from GET /api/system/ping"
        );
    }

    #[tokio::test]
    async fn a_job_that_was_not_deleted_keeps_bazarrs_text_and_points_at_the_job_list() {
        let upstream = InMemory::new();
        upstream.respond(
            Method::DELETE,
            "/api/system/jobs",
            Canned::status(StatusCode::BAD_REQUEST, "Job ID not provided"),
        );
        let job = JobId::new(5).unwrap();
        assert_eq!(
            text(upstream.client().jobs().delete(job).await.unwrap_err()),
            "Bazarr rejected the request (HTTP 400): Job ID not provided; job 5 is not pending or \
             does not exist; use a pending job from bazarr_list_system_jobs"
        );
    }

    #[tokio::test]
    async fn a_refused_key_keeps_bazarrs_text() {
        let error = ping_error(Canned::status(StatusCode::UNAUTHORIZED, " from\nBazarr ")).await;
        assert_eq!(
            text(error),
            "Bazarr rejected the API key (401):  from\nBazarr "
        );
    }

    #[test]
    fn an_unknown_outcome_says_to_list_before_retrying() {
        let message = text(Error::Timeout {
            kind: TimeoutKind::Request,
            method: Method::POST,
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
