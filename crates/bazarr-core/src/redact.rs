//! Masks credentials in data before it is shown.
//!
//! [`Redacted`] is how presentable output is built: its constructor serialises
//! a value once and applies one ruleset to it. Values under credential-like
//! object keys, URL user information, sensitive query, fragment and path
//! values, `Authorization`, `Cookie` and `X-Api-Key` header forms, and
//! sensitive `key=value` or `key: value` assignments in free text all become
//! [`MASKED_VALUE`]. [`BazarrClient::redact`](crate::BazarrClient::redact) also
//! masks the configured API key wherever it appears. [`redact_text`] applies
//! the free-text rules to one string.

mod free_text;
mod json;
mod keys;
mod literal;
mod redacted;
mod url;

pub use self::free_text::redact_text;
pub(crate) use self::literal::redact_text_with_key;
pub use self::redacted::{MASKED_VALUE, Redacted};

#[cfg(test)]
mod tests;
