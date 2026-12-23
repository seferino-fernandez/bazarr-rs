//! The [`Redacted`] wrapper that presentable values pass through.

use std::borrow::Cow;
use std::marker::PhantomData;

use serde::Serialize;
use serde_json::Value;

use super::free_text::redact_text;
use super::json::redact_json;
use super::literal::mask_api_key;
use secrecy::SecretString;

/// The value that replaces every masked credential.
pub const MASKED_VALUE: &str = "********";

/// Data of type `T` that has been serialised and redacted exactly once.
///
/// [`Redacted::new`] and [`BazarrClient::redact`](crate::BazarrClient::redact) are
/// the only constructors, so a `Redacted<T>` never holds unredacted data. It
/// serialises as the masked JSON and, with the `schema` feature, has `T`'s
/// JSON schema.
///
/// # Examples
///
/// ```
/// use bazarr_core::redact::Redacted;
///
/// let redacted = Redacted::new(&serde_json::json!({ "apiKey": "k", "name": "n" }))?;
/// assert_eq!(redacted.as_value()["apiKey"], "********");
/// assert_eq!(redacted.as_value()["name"], "n");
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// Raw JSON cannot become a `Redacted` without the redaction pass:
///
/// ```compile_fail,E0277
/// use bazarr_core::redact::Redacted;
///
/// let raw: Redacted<serde_json::Value> = serde_json::json!({ "apiKey": "k" }).into();
/// ```
pub struct Redacted<T> {
    value: Value,
    _type: PhantomData<fn() -> T>,
}

impl<T: Serialize> Redacted<T> {
    /// Serialises `data` once and applies the redaction ruleset.
    ///
    /// A number or bool under a sensitive key becomes the string
    /// [`MASKED_VALUE`], so the result is never decoded back into `T`.
    ///
    /// # Errors
    ///
    /// Returns the [`serde_json::Error`] when `data` cannot be serialised to
    /// JSON, such as a map with non-string keys.
    pub fn new(data: &T) -> Result<Self, serde_json::Error> {
        Self::with_api_key(data, None)
    }

    /// Like [`Redacted::new`], also masking `api_key` in every string leaf.
    pub(crate) fn with_api_key(
        data: &T,
        api_key: Option<&SecretString>,
    ) -> Result<Self, serde_json::Error> {
        let mut value = serde_json::to_value(data)?;
        redact_json(&mut value, &|text| match mask_api_key(text, api_key) {
            Cow::Borrowed(text) => redact_text(text),
            Cow::Owned(text) => Cow::Owned(redact_text(&text).into_owned()),
        });
        Ok(Self {
            value,
            _type: PhantomData,
        })
    }
}

impl<T> Redacted<T> {
    /// Erases the original type without serialising or redacting again.
    #[must_use]
    pub fn erase(self) -> Redacted<Value> {
        Redacted {
            value: self.value,
            _type: PhantomData,
        }
    }

    /// Borrows the redacted JSON.
    #[must_use]
    pub const fn as_value(&self) -> &Value {
        &self.value
    }

    /// Moves the redacted JSON out without copying it.
    #[must_use]
    pub fn into_value(self) -> Value {
        self.value
    }
}

impl<T> std::fmt::Debug for Redacted<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Redacted").finish_non_exhaustive()
    }
}

impl<T> Serialize for Redacted<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(serializer)
    }
}

#[cfg(feature = "schema")]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Redacted<T> {
    fn schema_name() -> Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }

    fn inline_schema() -> bool {
        T::inline_schema()
    }
}
