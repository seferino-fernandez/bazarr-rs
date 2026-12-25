//! `bazarr man`: generate man pages for the CLI and all subcommands.

use std::fs;
use std::io;
use std::path::Path;

use clap::Command;

/// Generates man pages for `cmd` and all subcommands into `out_dir`, creating
/// the directory if it does not exist.
///
/// Needs no config or API client, so this can run before any client is built.
///
/// # Errors
///
/// Returns an error naming `out_dir` when it cannot be created or a man page
/// cannot be generated or written.
pub(crate) fn run(cmd: Command, out_dir: &Path) -> io::Result<()> {
    fs::create_dir_all(out_dir)
        .and_then(|()| clap_mangen::generate_to(cmd, out_dir))
        .map_err(|error| io::Error::other(format!("{}: {error}", out_dir.display())))
}
