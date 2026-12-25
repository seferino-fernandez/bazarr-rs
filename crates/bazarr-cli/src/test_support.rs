//! Builders shared by the CLI's unit tests.

use serde::Serialize;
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

/// Turns typed records into what the client returns for them.
pub(crate) fn sent<T: Serialize, R: DeserializeOwned>(records: &T) -> R {
    serde_json::from_value(serde_json::to_value(records).unwrap()).unwrap()
}

/// Decodes a record whose only fields are `ids`, so every other field takes
/// its absent-from-the-response value.
pub(crate) fn bare<T: DeserializeOwned>(ids: Value) -> T {
    serde_json::from_value(ids).unwrap()
}
