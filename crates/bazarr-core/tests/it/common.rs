//! Helpers shared by the core library's integration tests.

use std::ffi::OsStr;
use std::process::Command;

/// Starts building a child process for `program` with an empty environment,
/// so no variable from the host, such as a proxy setting, reaches it.
///
/// Two variables pass through when they are set: `LLVM_PROFILE_FILE`, so a
/// coverage run still counts what the child executes, and `SystemRoot`,
/// without which Windows cannot load some system libraries.
pub(crate) fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command.env_clear();
    for name in ["LLVM_PROFILE_FILE", "SystemRoot"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}
