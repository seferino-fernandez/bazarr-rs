//! Builders shared by the CLI's unit tests.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::output::{OutputFormat, Presentation, Redactor, TableWidth};

/// A fixed-width, colourless presentation with no client.
pub(crate) fn plain(format: OutputFormat) -> Presentation<'static> {
    Presentation {
        redactor: Redactor::new(None),
        format,
        width: TableWidth::Fixed(120),
        color: false,
    }
}

/// Decodes a record whose only fields are `ids`, so every other field takes
/// its absent-from-the-response value.
pub(crate) fn bare<T: DeserializeOwned>(ids: Value) -> T {
    serde_json::from_value(ids).unwrap()
}
