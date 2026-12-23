//! Masks the configured API key wherever it appears in text.

use std::borrow::Cow;

use super::MASKED_VALUE;
use super::free_text::redact_text;
use secrecy::{ExposeSecret, SecretString};

/// Masks the API key, literally and percent-encoded, then applies the
/// free-text rules.
pub(crate) fn redact_text_with_key(text: &str, api_key: Option<&SecretString>) -> String {
    let text = mask_api_key(text, api_key);
    redact_text(&text).into_owned()
}

/// Masks every occurrence of the API key and of its percent-encoded form,
/// borrowing `text` when it holds neither.
pub(super) fn mask_api_key<'a>(text: &'a str, api_key: Option<&SecretString>) -> Cow<'a, str> {
    let Some(key) = api_key
        .map(ExposeSecret::expose_secret)
        .filter(|key| !key.is_empty())
    else {
        return Cow::Borrowed(text);
    };
    let mut text = Cow::Borrowed(text);
    if text.contains(key) {
        text = Cow::Owned(text.replace(key, MASKED_VALUE));
    }
    let encoded = percent_encode(key);
    if encoded != key && text.contains(&encoded) {
        text = Cow::Owned(text.replace(&encoded, MASKED_VALUE));
    }
    text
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
