//! The MCP server's integration tests, compiled as one test binary.

#![expect(
    clippy::unwrap_used,
    reason = "a test helper that cannot do its setup fails the test that called it"
)]

mod common;

mod process;
mod stdio;
