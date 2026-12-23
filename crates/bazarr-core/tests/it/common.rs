//! Helpers shared by the core library's integration tests.

use std::ffi::OsStr;
use std::process::Command;

/// Starts building a child process for `program` with an empty environment,
/// so no variable from the host, such as a proxy setting, reaches it.
///
/// `LLVM_PROFILE_FILE` passes through when set, so a coverage run still
/// counts what the child executes.
pub(crate) fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}
