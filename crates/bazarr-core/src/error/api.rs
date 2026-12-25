use super::http::is_write;
use reqwest::Method;
use secrecy::{ExposeSecret, SecretString};
use thiserror::Error;

/// Caps how much of a non-success response body is read and kept.
pub(crate) const MAX_ERROR_BODY_BYTES: usize = 8192;

/// Stands in for the API key in an error message.
const MASKED_KEY: &str = "********";

/// Describes a non-success response from Bazarr.
///
/// The message is the text of a JSON string body, the first non-empty
/// `message`, `detail`, or `error.message` field of a JSON object, or else the
/// body text. It is capped at 8192 bytes, ending with an ellipsis (`U+2026`)
/// when cut, and has the client's API key masked. Only this crate can build
/// one.
///
/// # Examples
///
/// ```compile_fail,E0451
/// let error = bazarr_core::ApiError {
///     method: bazarr_core::Method::GET,
///     status: 500,
///     message: String::new(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("API error ({status}): {message}")]
pub struct ApiError {
    method: Method,
    status: u16,
    message: String,
}

impl ApiError {
    /// Builds the error for a `status` response to a `method` request, whose
    /// body is `body`.
    ///
    /// Only the first [`MAX_ERROR_BODY_BYTES`] bytes are read; a longer body
    /// (the HTTP transport stops one byte past the cap) is marked as cut.
    /// Masking can lengthen the text, so the cap applies again afterwards.
    pub(crate) fn from_body(
        method: Method,
        status: u16,
        body: &[u8],
        api_key: Option<&SecretString>,
    ) -> Self {
        let capped = body.get(..MAX_ERROR_BODY_BYTES).unwrap_or(body);
        let cut = capped.len() < body.len();
        let text = String::from_utf8_lossy(capped);
        let message = json_message(&text).unwrap_or_else(|| text.into_owned());
        let mut message = mask_api_key(message, api_key, cut);
        if cut || message.len() > MAX_ERROR_BODY_BYTES {
            message.truncate(message.floor_char_boundary(MAX_ERROR_BODY_BYTES));
            message.push('…');
        }
        Self {
            method,
            status,
            message,
        }
    }

    /// Returns the response's HTTP status code.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Returns true for a write that Bazarr may have applied: a proxy in front
    /// of it answers 502 or 504 when it did not get Bazarr's own answer.
    pub(super) fn outcome_unknown(&self) -> bool {
        is_write(&self.method) && matches!(self.status, 502 | 504)
    }

    /// Returns the capped error message, with the client's API key masked.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Returns the text of a JSON string body, or the first non-empty `message`,
/// `detail`, or `error.message` string of a JSON object.
fn json_message(body: &str) -> Option<String> {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
    if let serde_json::Value::String(text) = parsed {
        return Some(text);
    }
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

/// Masks every occurrence of the API key and of its percent-encoded form. When
/// `cut`, also drops the start of either form that the cut left at the end.
fn mask_api_key(text: String, api_key: Option<&SecretString>, cut: bool) -> String {
    let Some(key) = api_key
        .map(ExposeSecret::expose_secret)
        .filter(|key| !key.is_empty())
    else {
        return text;
    };
    let encoded = percent_encode(key);
    let mut masked = text.replace(key, MASKED_KEY).replace(&encoded, MASKED_KEY);
    if cut {
        let partial = partial_suffix(&masked, key).max(partial_suffix(&masked, &encoded));
        masked.truncate(masked.len().saturating_sub(partial));
    }
    masked
}

/// Returns the length of the longest proper prefix of `key` that ends `text`.
fn partial_suffix(text: &str, key: &str) -> usize {
    key.char_indices()
        .rev()
        .map(|(end, _)| end)
        .find(|end| key.get(..*end).is_some_and(|start| text.ends_with(start)))
        .unwrap_or(0)
}

/// Percent-encodes every byte outside the URL unreserved set, as a query
/// string carrying the key would.
fn percent_encode(value: &str) -> String {
    value.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            push_percent_escape(&mut encoded, byte);
        }
        encoded
    })
}

/// Appends `%XY`, the uppercase hex escape of `byte`.
fn push_percent_escape(encoded: &mut String, byte: u8) {
    encoded.push('%');
    for nibble in [byte >> 4, byte & 0x0f] {
        // A nibble is always a valid hex digit, so this always pushes one.
        encoded.extend(
            char::from_digit(u32::from(nibble), 16).map(|digit| digit.to_ascii_uppercase()),
        );
    }
}
