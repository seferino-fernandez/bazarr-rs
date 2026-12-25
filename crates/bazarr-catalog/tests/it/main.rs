//! The operation catalogue's integration tests, compiled as one test binary.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test helper that cannot do its setup fails the test that called it"
)]

mod common;

mod checks;
mod inventory;
mod policy;
mod receipts;
mod requests;
mod spec;
