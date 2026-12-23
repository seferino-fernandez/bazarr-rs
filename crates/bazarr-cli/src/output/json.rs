//! JSON and plain-line writers.

use std::io::{self, Write};

use serde::Serialize;

pub(crate) fn write_line(out: &mut impl Write, line: &str) -> io::Result<()> {
    writeln!(out, "{line}")
}

/// Renders `data` as pretty JSON and writes it to `out`.
///
/// # Errors
///
/// Returns an error when `data` cannot be serialized as JSON or `out` fails.
/// A failure can leave a partial JSON document in the writer.
pub(crate) fn write_json<T: Serialize + ?Sized>(out: &mut impl Write, data: &T) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, data).map_err(|error| {
        io::Error::new(error.io_error_kind().unwrap_or(io::ErrorKind::Other), error)
    })?;
    writeln!(out)
}
