//! Masks credentials in a JSON value.

use std::borrow::Cow;

use serde_json::Value;

use super::MASKED_VALUE;
use super::keys::is_sensitive_key;

/// Masks every leaf under a sensitive object key and rewrites every other
/// string leaf with `redact_string`.
pub(super) fn redact_json(value: &mut Value, redact_string: &impl Fn(&str) -> Cow<'_, str>) {
    match value {
        Value::Array(items) => {
            for item in items {
                redact_json(item, redact_string);
            }
        }
        Value::Object(object) => {
            for (key, member) in object {
                if is_sensitive_key(key) {
                    mask_leaves(member);
                } else {
                    redact_json(member, redact_string);
                }
            }
        }
        Value::String(string) => {
            if let Cow::Owned(redacted) = redact_string(string) {
                *string = redacted;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Replaces every non-null leaf with [`MASKED_VALUE`], keeping the shape of
/// arrays and objects so a reader still sees what kind of value was there.
fn mask_leaves(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(mask_leaves),
        Value::Object(object) => object.values_mut().for_each(mask_leaves),
        Value::Null => {}
        Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            *value = Value::String(MASKED_VALUE.to_owned());
        }
    }
}
