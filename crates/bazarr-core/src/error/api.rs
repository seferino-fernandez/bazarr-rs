use crate::redact;
use secrecy::SecretString;
use thiserror::Error;

/// Caps how much of a non-success response body is read and kept.
pub(crate) const MAX_ERROR_BODY_BYTES: usize = 8192;

/// Describes a non-success response from Bazarr.
///
/// The message is the first non-empty `message`, `detail`, or
/// `error.message` field of a JSON body, or else the body text. It is capped at
/// 8192 bytes, ending with an ellipsis (`U+2026`) when cut, and has the API
/// key and common secret assignments masked. Only this crate can build one.
///
/// # Examples
///
/// ```compile_fail,E0451
/// let error = bazarr_core::ApiError { status: 500, message: String::new() };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("API error ({status}): {message}")]
pub struct ApiError {
    status: u16,
    message: String,
}

impl ApiError {
    /// Builds the error for a `status` response whose body is `body`.
    ///
    /// Only the first [`MAX_ERROR_BODY_BYTES`] bytes are read; a longer body
    /// (the HTTP transport stops one byte past the cap) is marked as cut.
    /// Redaction can lengthen the text, so the cap applies again afterwards.
    pub(crate) fn from_body(status: u16, body: &[u8], api_key: Option<&SecretString>) -> Self {
        let capped = body.get(..MAX_ERROR_BODY_BYTES).unwrap_or(body);
        let cut = capped.len() < body.len();
        let text = String::from_utf8_lossy(capped);
        let message = json_message(&text).unwrap_or_else(|| text.into_owned());
        let mut message = redact::redact_text_with_key(&message, api_key);
        if cut || message.len() > MAX_ERROR_BODY_BYTES {
            message.truncate(message.floor_char_boundary(MAX_ERROR_BODY_BYTES));
            message.push('…');
        }
        Self { status, message }
    }

    /// Returns the response's HTTP status code.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Returns the capped, redacted error message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Returns the first non-empty `message`, `detail`, or `error.message` string
/// of a JSON body.
fn json_message(body: &str) -> Option<String> {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
    [
        parsed.get("message"),
        parsed.get("detail"),
        parsed.get("error").and_then(|error| error.get("message")),
    ]
    .into_iter()
    .flatten()
    .filter_map(serde_json::Value::as_str)
    .find(|message| !message.is_empty())
    .map(str::to_owned)
}
