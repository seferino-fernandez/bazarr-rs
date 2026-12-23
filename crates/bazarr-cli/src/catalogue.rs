//! The command tree and parsing of every Bazarr operation, built from the
//! catalogue's CLI faces.

mod examples;
mod groups;
mod parse;
mod tree;

#[cfg(test)]
mod tests;

#[cfg(test)]
use groups::GROUPS;
pub(crate) use parse::invocation;
pub(crate) use tree::{augment, has_command};
