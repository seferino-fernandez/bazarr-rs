//! Helpers shared by the MCP server's integration tests.

use std::path::{Path, PathBuf};

/// Starts building a run of the binary `bin` in a hermetic environment.
///
/// The environment is cleared, so nothing from the host, such as a
/// developer's `BAZARR_*` settings or `RUST_BACKTRACE`, reaches the child.
/// It then holds only `NO_COLOR=1`, `TZ=UTC` and a `BAZARR_CONFIG` naming an
/// empty file, plus two variables when they are set: `LLVM_PROFILE_FILE`, so a
/// coverage run still counts what the child executes, and `SystemRoot`, without
/// which Windows cannot load some system libraries.
pub(crate) fn command(bin: &str) -> assert_cmd::Command {
    assert_cmd::Command::from_std(process(bin))
}

/// [`command`] as a standard command, for a child the test talks to while
/// it runs.
pub(crate) fn process(bin: &str) -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin(bin));
    command
        .env_clear()
        .env("NO_COLOR", "1")
        .env("TZ", "UTC")
        .env("BAZARR_CONFIG", empty_config());
    for name in ["LLVM_PROFILE_FILE", "SystemRoot"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// The path of an empty configuration file, which keeps a developer's own one
/// out of a run.
fn empty_config() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/empty.toml")
}
