//! Masks credentials in free text.
//!
//! Every rule reads each byte a bounded number of times, so redaction is
//! linear in the length of the text, and text that no rule touches is
//! returned without being copied.

use std::borrow::Cow;
use std::ops::Range;

use super::MASKED_VALUE;
use super::keys::sensitive_key;
use super::url::mask_user_info;

/// Masks credentials in one string, borrowing `text` when nothing is masked.
///
/// URL user information is masked, then the value after each sensitive name
/// in a `name=value`, `name: value` or `"name": "value"` assignment, a URL
/// query or fragment pair, or a `/name/value` path. An `Authorization` value
/// keeps its `Bearer` or `Basic` scheme, and a `Cookie` header is masked to
/// the end of its line.
///
/// # Examples
///
/// ```
/// use bazarr_core::redact::redact_text;
///
/// assert_eq!(
///     redact_text("GET http://u:p@host/api?apikey=abc&page=1"),
///     "GET http://********@host/api?apikey=********&page=1"
/// );
/// ```
pub fn redact_text(text: &str) -> Cow<'_, str> {
    match mask_user_info(text) {
        Some(masked) => Cow::Owned(mask_assignments(&masked).unwrap_or(masked)),
        None => mask_assignments(text).map_or(Cow::Borrowed(text), Cow::Owned),
    }
}

/// Bytes that can make up a key name, including the `%` of an escape.
fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'%')
}

/// Bytes that end an unquoted value.
fn ends_value(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"\x0b&#;,\"'<>()[]{}".contains(&byte)
}

/// Bytes that end a URL path segment.
fn ends_segment(byte: u8) -> bool {
    byte.is_ascii_whitespace() || b"/?#\"'<>`".contains(&byte)
}

/// Masks the value of every sensitive assignment, returning `None` when
/// there is none.
fn mask_assignments(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out: Option<String> = None;
    let mut copied = 0;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        if !is_name_byte(byte) {
            at = at.saturating_add(1);
            continue;
        }
        let name_end = run_end(bytes, at, |next| !is_name_byte(next));
        let value = text
            .get(at..name_end)
            .and_then(sensitive_key)
            .and_then(|key| value_range(bytes, at, name_end, key));
        let Some(value) = value else {
            at = name_end;
            continue;
        };
        let masked = out.get_or_insert_with(|| String::with_capacity(text.len()));
        masked.push_str(text.get(copied..value.start).unwrap_or_default());
        masked.push_str(MASKED_VALUE);
        copied = value.end;
        at = value.end;
    }
    let mut masked = out?;
    masked.push_str(text.get(copied..).unwrap_or_default());
    Some(masked)
}

/// Returns the first position at or after `from` whose byte satisfies
/// `stop`, or the end of `bytes`.
fn run_end(bytes: &[u8], from: usize, stop: impl Fn(u8) -> bool) -> usize {
    bytes.get(from..).map_or(bytes.len(), |rest| {
        rest.iter()
            .position(|&byte| stop(byte))
            .map_or(bytes.len(), |len| from.saturating_add(len))
    })
}

/// Finds the non-empty value of the sensitive name `key` spanning
/// `name_start..name_end`.
fn value_range(
    bytes: &[u8],
    name_start: usize,
    name_end: usize,
    key: &str,
) -> Option<Range<usize>> {
    let after_slash = name_start
        .checked_sub(1)
        .and_then(|before| bytes.get(before))
        == Some(&b'/');
    if after_slash && bytes.get(name_end) == Some(&b'/') {
        let start = name_end.saturating_add(1);
        return non_empty(start..run_end(bytes, start, ends_segment));
    }
    let mut pos = name_end;
    if bytes
        .get(pos)
        .is_some_and(|&byte| byte == b'"' || byte == b'\'')
    {
        pos = pos.saturating_add(1);
    }
    pos = skip_blanks(bytes, pos);
    let header = match bytes.get(pos) {
        Some(b'=') => false,
        Some(b':') if bytes.get(pos.saturating_add(1)) != Some(&b'/') => true,
        _ => return None,
    };
    pos = pos.saturating_add(1);
    if header {
        pos = skip_blanks(bytes, pos);
    }
    if let Some(&quote) = bytes
        .get(pos)
        .filter(|&&byte| byte == b'"' || byte == b'\'')
    {
        let start = pos.saturating_add(1);
        return non_empty(start..quoted_end(bytes, start, quote));
    }
    match key {
        "authorization" => non_empty(authorization_value(bytes, pos)),
        "cookie" | "setcookie" if header => non_empty(pos..line_end(bytes, pos)),
        _ => non_empty(pos..run_end(bytes, pos, ends_value)),
    }
}

/// Keeps a `Bearer` or `Basic` scheme and returns its credentials; any other
/// authorization value is masked to the end of its line.
fn authorization_value(bytes: &[u8], pos: usize) -> Range<usize> {
    let word_end = run_end(bytes, pos, |byte| !byte.is_ascii_alphabetic());
    let is_scheme = bytes.get(pos..word_end).is_some_and(|word| {
        word.eq_ignore_ascii_case(b"bearer") || word.eq_ignore_ascii_case(b"basic")
    });
    if is_scheme
        && bytes
            .get(word_end)
            .is_some_and(|&byte| byte == b' ' || byte == b'\t')
    {
        let start = skip_blanks(bytes, word_end);
        start..run_end(bytes, start, ends_value)
    } else {
        pos..line_end(bytes, pos)
    }
}

/// Finds the closing `quote` at or after `start`, skipping backslash
/// escapes, or the end of the text when the quote is never closed.
fn quoted_end(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut pos = start;
    while let Some(&byte) = bytes.get(pos) {
        if byte == quote {
            return pos;
        }
        let width = if byte == b'\\' { 2 } else { 1 };
        pos = pos.saturating_add(width);
    }
    bytes.len()
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    run_end(bytes, from, |byte| {
        byte == b'\n' || byte == b'\r' || byte == b'"'
    })
}

fn skip_blanks(bytes: &[u8], from: usize) -> usize {
    run_end(bytes, from, |byte| byte != b' ' && byte != b'\t')
}

fn non_empty(range: Range<usize>) -> Option<Range<usize>> {
    (range.start < range.end).then_some(range)
}
