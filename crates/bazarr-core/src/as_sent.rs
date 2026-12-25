//! [`AsSent`]: a typed record that keeps the JSON Bazarr sent for it.

use std::fmt;
use std::ops::Deref;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// Pairs a typed record with the JSON Bazarr sent for it.
///
/// It dereferences to the record, so fields read as usual. Serializing it
/// writes Bazarr's own JSON: the same fields in the same order, with the
/// nulls, zero ids and unknown fields the record does not hold.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::{AsSent, Backup};
///
/// let sent = r#"{"type":"zip","filename":"a.zip","date":null,"new":1}"#;
/// let backup: AsSent<Backup> = serde_json::from_str(sent)?;
/// assert_eq!(backup.filename.as_deref(), Some("a.zip"));
/// assert_eq!(serde_json::to_string(&backup)?, sent);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct AsSent<T> {
    record: T,
    json: Value,
}

impl<T> AsSent<T> {
    /// Returns the JSON Bazarr sent.
    #[must_use]
    pub fn json(&self) -> &Value {
        &self.json
    }

    /// Returns the typed record and drops the JSON.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.record
    }
}

impl<T> Deref for AsSent<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.record
    }
}

/// Shows the typed record.
impl<T: fmt::Debug> fmt::Debug for AsSent<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.record.fmt(f)
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for AsSent<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Value::deserialize(deserializer)?;
        let record = T::deserialize(&json).map_err(D::Error::custom)?;
        Ok(Self { record, json })
    }
}

impl<T> Serialize for AsSent<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.json.serialize(serializer)
    }
}

/// Describes the fields the typed record knows.
#[cfg(feature = "schema")]
impl<T: schemars::JsonSchema> schemars::JsonSchema for AsSent<T> {
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }
}

#[cfg(test)]
mod tests {
    use crate::models::{AsSent, EpisodeHistoryEntry};

    #[test]
    fn serializing_keeps_what_the_record_does_not_hold() {
        let sent = r#"{"score":null,"sonarrSeriesId":0,"new":{"b":1,"a":[2.5]},"action":99}"#;
        let entry: AsSent<EpisodeHistoryEntry> = serde_json::from_str(sent).unwrap();
        assert_eq!(entry.sonarr_series_id, None);
        assert_eq!(serde_json::to_string(&entry).unwrap(), sent);
    }

    #[test]
    fn a_record_that_does_not_decode_reports_the_same_problem_as_its_type() {
        let sent = r#"[{"score":1}]"#;
        let plain = serde_json::from_str::<Vec<EpisodeHistoryEntry>>(sent).unwrap_err();
        let kept = serde_json::from_str::<Vec<AsSent<EpisodeHistoryEntry>>>(sent).unwrap_err();
        let problem = "invalid type: integer `1`, expected a string";
        assert!(plain.to_string().starts_with(problem), "{plain}");
        assert!(kept.to_string().starts_with(problem), "{kept}");
        assert_eq!(kept.classify(), plain.classify());
    }
}
