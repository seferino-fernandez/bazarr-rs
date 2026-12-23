//! Output formatting helpers for the `bazarr` CLI.

mod csv;
pub(crate) mod detail;
mod emit;
pub(crate) mod format;
mod json;
pub(crate) mod list;
mod redactor;
mod table;

#[cfg(test)]
mod tests;

pub(crate) use csv::write_csv;
pub(crate) use emit::{Outcome, Status, emit};
pub(crate) use format::{bool_label, cell, paging_footer};
pub(crate) use json::{write_json, write_line};
pub(crate) use list::{ListView, page_footer};
pub(crate) use redactor::{Presentation, Redactor};
pub(crate) use table::{OutputFormat, TableWidth, write_table_or_empty};
