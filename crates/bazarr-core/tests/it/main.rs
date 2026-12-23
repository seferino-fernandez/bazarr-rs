//! The core library's integration tests, compiled as one test binary.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test helper that cannot do its setup fails the test that called it"
)]

mod common;

mod goldens;
mod models;
mod transport;
