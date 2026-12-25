//! Injectable streams and their terminal facts.

use std::io::{self, BufRead, IsTerminal, Write};

use anstream::stream::RawStream;
use anstream::{AutoStream, ColorChoice};

/// Holds the standard streams one CLI run reads from and writes to.
///
/// Passed to [`run`](crate::run), [`run_with_env`](crate::run_with_env), and
/// [`run_with_client`](crate::run_with_client).
///
/// # Examples
///
/// ```
/// use bazarr_cli::{Stdio, run};
///
/// let mut out = Vec::new();
/// let mut err = Vec::new();
/// let _ = run(["bazarr", "--version"], Stdio {
///     out: &mut out,
///     err: &mut err,
///     stdin: &mut &b""[..],
/// });
/// assert!(String::from_utf8(out)?.starts_with("bazarr "));
/// assert!(err.is_empty());
/// # Ok::<(), std::string::FromUtf8Error>(())
/// ```
pub struct Stdio<'a, O: ?Sized, E: ?Sized, I: ?Sized> {
    /// Receives command output.
    pub out: &'a mut O,
    /// Receives errors, warnings and confirmation prompts.
    pub err: &'a mut E,
    /// Supplies answers to confirmation prompts.
    pub stdin: &'a mut I,
}

/// Extends [`Write`] with the terminal facts used by CLI rendering.
///
/// Implemented for [`Vec<u8>`] (non-terminal, uncolored) as well as
/// [`io::StdoutLock`] and [`io::StderrLock`].
pub trait Output: Write {
    /// Returns `true` when the handle is a terminal: tables on stdout then fit
    /// its width, and stderr can ask for confirmation.
    ///
    /// Defaults to `false`.
    fn is_terminal(&self) -> bool {
        false
    }

    /// Returns `true` when styled output should include ANSI color sequences.
    ///
    /// Defaults to `false`.
    fn color(&self) -> bool {
        false
    }
}

/// Extends [`BufRead`] with the terminal fact used by destructive confirmations.
///
/// Implemented for `&[u8]` (non-terminal) and [`io::StdinLock`].
pub trait Input: BufRead {
    /// Returns `true` when the CLI may prompt for interactive confirmation.
    ///
    /// Defaults to `false`.
    fn is_terminal(&self) -> bool {
        false
    }
}

impl Output for Vec<u8> {}
impl Input for &[u8] {}

impl Output for io::StdoutLock<'_> {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
    fn color(&self) -> bool {
        takes_ansi(io::stdout())
    }
}

impl Output for io::StderrLock<'_> {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
    fn color(&self) -> bool {
        takes_ansi(io::stderr())
    }
}

/// Returns `true` when ANSI escapes written to `stream` are wanted and shown as
/// colour.
///
/// A Windows console prints escapes as text until asked to interpret them,
/// which building the [`AutoStream`] does. An old console that refuses is left
/// without colour.
pub(crate) fn takes_ansi(stream: impl RawStream) -> bool {
    AutoStream::auto(stream).current_choice() == ColorChoice::AlwaysAnsi
}

impl Input for io::StdinLock<'_> {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}
