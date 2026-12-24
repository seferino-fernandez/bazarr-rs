//! Builders shared by the CLI's unit tests.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::output::{OutputFormat, Presentation, TableWidth};

/// A fixed-width, colourless presentation.
pub(crate) fn plain(format: OutputFormat) -> Presentation {
    Presentation {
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
