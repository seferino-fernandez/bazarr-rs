//! In-memory transport and request recording for adapter tests.
//!
//! These helpers are available with `test-util` and are not covered by semver.
//! Use [`InMemory`] to supply responses and inspect calls, or [`request_of`]
//! to capture the request made by one typed core call.

pub mod fixtures;
mod macros;
mod memory;

#[cfg(test)]
mod tests;

pub use memory::{Canned, InMemory, Recorded, RecordedBody, request_of};
