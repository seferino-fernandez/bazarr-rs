//! The one redaction step every rendered value passes through.

use std::io;

use bazarr_core::BazarrClient;
use bazarr_core::redact::Redacted;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{OutputFormat, TableWidth};

/// Redacts output through the client when there is one, so its API key is
/// masked too, and through the core ruleset alone otherwise.
#[derive(Clone, Copy)]
pub(crate) struct Redactor<'a> {
    client: Option<&'a BazarrClient>,
}

impl<'a> Redactor<'a> {
    pub(crate) fn new(client: Option<&'a BazarrClient>) -> Self {
        Self { client }
    }

    /// Serialises and redacts `value` once.
    pub(crate) fn redact<T: Serialize>(self, value: &T) -> io::Result<Redacted<T>> {
        match self.client {
            Some(client) => client.redact(value),
            None => Redacted::new(value),
        }
        .map_err(io::Error::other)
    }

    /// Redacts already-shaped cells and reads them back.
    ///
    /// Cells are strings with no object keys, so redaction keeps their type
    /// and they always decode back into `T`.
    pub(crate) fn redact_cells<T: Serialize + DeserializeOwned>(self, cells: &T) -> io::Result<T> {
        serde_json::from_value(self.redact(cells)?.into_value()).map_err(io::Error::other)
    }
}

/// How one outcome is presented: its format and table shape, and the
/// redaction its data passes through first.
#[derive(Clone, Copy)]
pub(crate) struct Presentation<'a> {
    pub(crate) redactor: Redactor<'a>,
    pub(crate) format: OutputFormat,
    pub(crate) width: TableWidth,
    pub(crate) color: bool,
}
