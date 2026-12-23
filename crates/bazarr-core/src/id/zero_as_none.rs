//! Serde helpers for an optional id field that Bazarr fills with `0` when the
//! reference is unset.
//!
//! Use with `#[serde(default, with = "crate::id::zero_as_none")]`:
//! `0`, `null` and a missing key all read as `None`, and `None` writes `null`.

use serde::de::value::I64Deserializer;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Writes `None` as `null` and an id as its integer.
///
/// # Errors
///
/// Returns the serializer's error.
#[expect(
    clippy::ref_option,
    reason = "serde's `with` passes the field by reference"
)]
pub(crate) fn serialize<T: Serialize, S: Serializer>(
    id: &Option<T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    id.serialize(serializer)
}

/// Reads `0` and `null` as `None`; any other value must be a valid id.
///
/// # Errors
///
/// Returns a decode error for a non-integer or a negative value.
pub(crate) fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    match Option::<i64>::deserialize(deserializer)? {
        None | Some(0) => Ok(None),
        Some(raw) => T::deserialize(I64Deserializer::<D::Error>::new(raw)).map(Some),
    }
}
