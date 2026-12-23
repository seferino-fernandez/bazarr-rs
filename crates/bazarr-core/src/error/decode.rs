use crate::call::{Route, Segments};
use reqwest::Method;
use serde_json::error::Category;
use std::fmt;

/// Replaces a value taken from a response body in decoder text.
const MASKED_VALUE: &str = "********";

/// Describes decoder text that names a value without a known safe form.
const UNMATCHED_DATA_MESSAGE: &str =
    "response contained data that does not match the expected type";

/// Describes why a success body could not be decoded.
///
/// Its text never holds values from the body: a type error keeps what was
/// expected and the kind of value found, while strings, numbers, variant and
/// field names, and custom decoder messages are dropped.
///
/// # Examples
///
/// ```
/// use bazarr_core::error::DeserializationError;
///
/// let source = serde_json::from_str::<u32>(r#""hunter2""#).unwrap_err();
/// let error = DeserializationError::from(source);
/// assert_eq!(error.to_string(), "invalid type: string, expected u32 at line 1 column 9");
/// assert!(!format!("{error:?}").contains("hunter2"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeserializationError {
    message: String,
    line: usize,
    column: usize,
}

impl DeserializationError {
    /// Returns the one-based line where decoding failed, or zero when unknown.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the column where decoding failed, or zero when unknown.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }
}

impl From<serde_json::Error> for DeserializationError {
    fn from(error: serde_json::Error) -> Self {
        Self {
            message: redact_serde_message(&error),
            line: error.line(),
            column: error.column(),
        }
    }
}

impl fmt::Display for DeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        if self.line > 0 {
            write!(f, " at line {} column {}", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for DeserializationError {}

/// Returns serde's message without its position and without body values.
fn redact_serde_message(error: &serde_json::Error) -> String {
    let full = error.to_string();
    let position = format!(" at line {} column {}", error.line(), error.column());
    let message = full.strip_suffix(&position).unwrap_or(&full);
    match error.classify() {
        Category::Io | Category::Syntax | Category::Eof => message.to_owned(),
        Category::Data => {
            redact_data_message(message).unwrap_or_else(|| UNMATCHED_DATA_MESSAGE.to_owned())
        }
    }
}

/// Rewrites serde's standard data-error texts, returning `None` for any other
/// text, since a custom message can quote anything.
fn redact_data_message(message: &str) -> Option<String> {
    for prefix in ["invalid type: ", "invalid value: "] {
        if let Some(rest) = message.strip_prefix(prefix) {
            let (unexpected, expected) = rest.rsplit_once(", expected ")?;
            let kind = unexpected
                .split(['"', '`'])
                .next()
                .unwrap_or_default()
                .trim();
            return Some(format!("{prefix}{kind}, expected {expected}"));
        }
    }
    for (prefix, empty) in [
        ("unknown variant ", ", there are no variants"),
        ("unknown field ", ", there are no fields"),
    ] {
        if message.starts_with(prefix) {
            // With no candidates, any `, expected ` in the message belongs to
            // the name taken from the body.
            if message.ends_with(empty) {
                return Some(format!("{prefix}{MASKED_VALUE}{empty}"));
            }
            let (_, expected) = message.rsplit_once(", expected ")?;
            return Some(format!("{prefix}{MASKED_VALUE}, expected {expected}"));
        }
    }
    ["missing field ", "duplicate field ", "invalid length "]
        .iter()
        .any(|prefix| message.starts_with(prefix))
        .then(|| message.to_owned())
}

/// Names the route a request went to, such as `GET /api/series`.
///
/// A raw request's path is caller-chosen, so it is named only by its method,
/// as `GET (raw request)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    method: Method,
    route: Option<Segments>,
}

impl Endpoint {
    /// Names the endpoint at `route`'s path segments.
    pub(crate) const fn new(method: Method, route: Segments) -> Self {
        Self {
            method,
            route: Some(route),
        }
    }

    /// Names a raw request, whose path is not kept.
    pub(crate) const fn raw(method: Method) -> Self {
        Self {
            method,
            route: None,
        }
    }

    /// Returns the request's HTTP method.
    #[must_use]
    pub fn method(&self) -> &Method {
        &self.method
    }
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.method)?;
        match self.route {
            Some(segments) => Route(segments).fmt(f),
            None => f.write_str("(raw request)"),
        }
    }
}
