//! Table rendering and the output-format and width choices.

use std::io::{self, Write};

use super::json::write_line;
use comfy_table::{ContentArrangement, Row, Table};

/// Output format for CLI commands.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum OutputFormat {
    /// Human-readable detail card / table (default).
    Table,
    /// JSON (pretty-printed).
    Json,
    /// CSV with a header row.
    Csv,
}
/// Terminal-width policy supplied by the output handle or a deterministic test.
#[derive(Clone, Copy)]
pub(crate) enum TableWidth {
    Auto,
    Full,
    Fixed(u16),
}

impl From<Option<u16>> for TableWidth {
    fn from(width: Option<u16>) -> Self {
        width.map_or(Self::Auto, Self::Fixed)
    }
}

/// How one outcome is presented: its format, table width and colour.
#[derive(Clone, Copy)]
pub(crate) struct Presentation {
    pub(crate) format: OutputFormat,
    pub(crate) width: TableWidth,
    pub(crate) color: bool,
}

/// Builds the [`comfy_table`] table for a list view.
///
/// `width` chooses terminal detection, full width for non-terminal handles, or
/// a fixed width for deterministic tests. Each data row is capped to
/// one line via [`Row::max_height`], so a cell wider than its column is
/// truncated to a single line ending in a Unicode ellipsis rather than wrapping.
/// This is a render-time effect only - the `rows` strings are never altered, so
/// the csv/json scripting contract is unaffected.
pub(super) fn build_table(
    headers: &[&str],
    rows: Vec<Vec<String>>,
    width: impl Into<TableWidth>,
) -> Table {
    let mut table = Table::new();
    table.set_content_arrangement(ContentArrangement::Dynamic);
    table.set_truncation_indicator("…");
    let width = match width.into() {
        TableWidth::Auto => table.width(),
        TableWidth::Full => None,
        TableWidth::Fixed(width) => Some(width),
    };
    // A terminal that does not know its size, such as a serial console or a
    // bare pty, reports no columns.
    match width.filter(|width| *width > 0) {
        Some(width) => table.set_width(width),
        None => table.force_no_tty(),
    };
    table.set_header(headers);
    for row in rows {
        let mut built = Row::from(row);
        built.max_height(1);
        table.add_row(built);
    }
    table
}

/// Renders `rows` as a [`comfy_table`] table with `headers` and writes it to
/// `out`. `width` selects automatic, full, or fixed table width.
///
/// # Errors
///
/// Returns an error when `out` fails.
pub(crate) fn write_table(
    out: &mut impl Write,
    headers: &[&str],
    rows: Vec<Vec<String>>,
    width: impl Into<TableWidth>,
) -> io::Result<()> {
    writeln!(out, "{}", build_table(headers, rows, width))
}

/// Table-mode list output into `out`: writes `empty_msg` when there are no
/// rows, otherwise the table (`width` as for [`write_table`]).
///
/// # Errors
///
/// Returns an error when `out` fails.
pub(crate) fn write_table_or_empty(
    out: &mut impl Write,
    headers: &[&str],
    rows: Vec<Vec<String>>,
    empty_msg: &str,
    width: impl Into<TableWidth>,
) -> io::Result<()> {
    if rows.is_empty() {
        write_line(out, empty_msg)
    } else {
        write_table(out, headers, rows, width)
    }
}
