//! Describes a TOML error without quoting the configuration file.

use crate::error::ConfigError;
use std::ops::Range;
use std::path::Path;

/// Placeholder for a value quoted by a parser message.
const MASK: &str = "********";

/// Builds a [`ConfigError::Toml`] that locates `error` in `text`.
///
/// `toml`'s `Display` quotes the offending source line, and a configuration
/// line can hold the API key, so only the message and span are used. The
/// message itself still quotes values for type errors (``invalid type:
/// integer `123`, expected a string``), so every `"..."` and `` `...` `` span in
/// it is masked as well. Only the keys expected in place of an unknown one are
/// kept, because they come from the code.
pub(super) fn describe(path: &Path, text: &str, error: &toml::de::Error) -> ConfigError {
    let message = error.message().trim_end();
    let expected = message
        .strip_prefix("unknown field `")
        .and_then(|rest| rest.rsplit_once("`, expected "));
    match expected {
        Some((_key, expected)) => unknown_key(path, text, error.span(), expected),
        None => locate(path, text, error.span(), mask_quoted(message)),
    }
}

/// Builds the error for a key at `span` that is not one of the `expected`
/// ones. The key itself is not named, because it is text from the file.
pub(super) fn unknown_key(
    path: &Path,
    text: &str,
    span: Option<Range<usize>>,
    expected: &str,
) -> ConfigError {
    locate(
        path,
        text,
        span,
        format!("unknown key, expected {expected}"),
    )
}

/// Builds a [`ConfigError::Toml`] that places `message` at the start of
/// `span`.
fn locate(path: &Path, text: &str, span: Option<Range<usize>>, message: String) -> ConfigError {
    let (line, column) = span
        .map(|span| {
            let before = text.get(..span.start).unwrap_or(text);
            // `split` yields one more piece than there are newlines, so the
            // count is already the one-based line number.
            let line = before.split('\n').count();
            let current = before.rsplit('\n').next().unwrap_or(before);
            (line, current.chars().count().saturating_add(1))
        })
        .unzip();
    ConfigError::Toml {
        path: path.to_path_buf(),
        line,
        column,
        message,
    }
}

/// Replaces the content of every `"..."` and `` `...` `` span with [`MASK`].
///
/// Serde quotes strings with `Debug`, so a `"` inside a `"..."` span arrives as
/// `\"`; a backslash there skips the next character instead of letting an
/// escaped quote end the span early. An unterminated span masks to the end.
fn mask_quoted(message: &str) -> String {
    let mut masked = String::with_capacity(message.len());
    let mut open: Option<char> = None;
    let mut escaped = false;
    for c in message.chars() {
        match open {
            None => {
                masked.push(c);
                if c == '"' || c == '`' {
                    masked.push_str(MASK);
                    open = Some(c);
                }
            }
            Some(_) if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(delimiter) if c == delimiter => {
                masked.push(c);
                open = None;
            }
            Some(_) => {}
        }
    }
    masked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_each_quoted_span_and_keeps_the_rest() {
        assert_eq!(
            mask_quoted(r#"invalid type: string "a\"b", expected `u64` here"#),
            r#"invalid type: string "********", expected `********` here"#
        );
    }

    #[test]
    fn masks_an_unterminated_span_to_the_end() {
        assert_eq!(mask_quoted("bad `leak"), "bad `********");
    }

    #[test]
    fn locates_the_error_by_line_and_column() {
        let text = "a = 1\nb = \"x\"\n";
        let error = toml::from_str::<std::collections::HashMap<String, u64>>(text).unwrap_err();
        let ConfigError::Toml { line, column, .. } = describe(Path::new("c.toml"), text, &error)
        else {
            panic!("expected a TOML error");
        };
        assert_eq!((line, column), (Some(2), Some(5)));
    }
}
