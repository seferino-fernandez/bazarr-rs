//! CSV rendering.

use std::io::{self, Write};

/// Writes a CSV field directly, doubling quotes inside quoted fields.
pub(super) fn write_csv_field(out: &mut impl Write, field: &str) -> io::Result<()> {
    if field.contains([',', '"', '\n', '\r']) {
        out.write_all(b"\"")?;
        let mut parts = field.split('"');
        if let Some(first) = parts.next() {
            out.write_all(first.as_bytes())?;
        }
        for part in parts {
            out.write_all(b"\"\"")?;
            out.write_all(part.as_bytes())?;
        }
        out.write_all(b"\"")
    } else {
        out.write_all(field.as_bytes())
    }
}

fn write_csv_row<'a>(
    out: &mut impl Write,
    fields: impl IntoIterator<Item = &'a str>,
) -> io::Result<()> {
    for (index, field) in fields.into_iter().enumerate() {
        if index != 0 {
            out.write_all(b",")?;
        }
        write_csv_field(out, field)?;
    }
    writeln!(out)
}

/// Renders `rows` as CSV with a `headers` row and writes it to `out`.
///
/// # Errors
///
/// Returns an error when `out` fails.
pub(crate) fn write_csv(
    out: &mut impl Write,
    headers: &[&str],
    rows: &[Vec<String>],
) -> io::Result<()> {
    write_csv_row(out, headers.iter().copied())?;
    for row in rows {
        write_csv_row(out, row.iter().map(String::as_str))?;
    }
    Ok(())
}
