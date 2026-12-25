//! `bazarr-mcp completions`: generate a static shell completion script.

use std::io::{self, Write};

use clap::{Command, ValueEnum};
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;

/// Shells a static completion script can be generated for.
///
/// Extends `clap_complete`'s built-in [`Shell`] set with Nushell (via
/// `clap_complete_nushell`), which `clap_complete` does not ship.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    Nushell,
    #[value(name = "powershell")]
    PowerShell,
    Zsh,
}

/// Writes a static shell completion script for `cmd` to `out`.
///
/// Static completion scripts need no config, so this can run before the server
/// loads any configuration. A reader that closes the pipe early, such as
/// `head`, is not a failure.
///
/// # Errors
///
/// Returns an error when `out` cannot be written.
pub(crate) fn run(
    shell: CompletionShell,
    mut cmd: Command,
    out: &mut impl Write,
) -> io::Result<()> {
    let name = cmd.get_name().to_string();
    // The generators panic when a write fails, which a `Vec` never does.
    let mut script = Vec::new();
    match shell {
        CompletionShell::Bash => generate(Shell::Bash, &mut cmd, name, &mut script),
        CompletionShell::Elvish => generate(Shell::Elvish, &mut cmd, name, &mut script),
        CompletionShell::Fish => generate(Shell::Fish, &mut cmd, name, &mut script),
        CompletionShell::PowerShell => generate(Shell::PowerShell, &mut cmd, name, &mut script),
        CompletionShell::Zsh => generate(Shell::Zsh, &mut cmd, name, &mut script),
        CompletionShell::Nushell => generate(Nushell, &mut cmd, name, &mut script),
    }
    match out.write_all(&script).and_then(|()| out.flush()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind, Write};

    use clap::CommandFactory;

    use super::{CompletionShell, run};
    use crate::shared::Args;

    /// An output on which every write fails.
    struct Failing(ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_write_is_an_error_unless_the_reader_has_gone() {
        for (kind, expected) in [
            (ErrorKind::StorageFull, Err(ErrorKind::StorageFull)),
            (ErrorKind::BrokenPipe, Ok(())),
        ] {
            let written = run(CompletionShell::Bash, Args::command(), &mut Failing(kind));
            assert_eq!(written.map_err(|error| error.kind()), expected, "{kind}");
        }
    }
}
