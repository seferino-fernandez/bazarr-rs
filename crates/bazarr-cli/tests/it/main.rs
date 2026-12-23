//! The CLI's integration tests, compiled as one test binary.
//!
//! The modules share one binary so the harness in `common` and the CLI's
//! dependencies link once, not once per file.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test helper that cannot do its setup fails the test that called it"
)]

mod common;

mod blacklist;
mod cli;
mod confirm;
mod episodes;
mod exit_codes;
mod gate_tests;
mod history;
mod in_process;
mod languages;
mod library;
mod movies;
mod possible_values;
mod profiles;
mod providers;
mod render_snapshots;
mod series;
mod structure;
mod subtitles;
mod system;
mod write_receipt;
