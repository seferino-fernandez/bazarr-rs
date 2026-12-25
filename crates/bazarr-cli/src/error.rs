//! [`CliError`]: every way a run fails after parsing, its exit status and
//! the lines it prints on stderr.

use std::io::{self, Write};
use std::process::ExitCode;

use bazarr_catalog::Failure;
use bazarr_core::Error;

/// A failed run.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
    /// The command line asks for something the command cannot do.
    #[error("{0}")]
    Usage(String),
    /// Bazarr, the transport or the configuration failed.
    #[error("{}", runtime_message(.0))]
    Runtime(Error),
    /// Writing the result failed.
    #[error("writing output: {0}")]
    Output(io::Error),
    /// A check ran and reported failure.
    #[error("{0}")]
    CheckFailed(String),
    /// A destructive operation was refused or aborted at its confirmation.
    #[error("{0}")]
    Confirm(String),
}

impl CliError {
    /// Returns the documented process status for this failure.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Output(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
            Self::Runtime(_) | Self::Output(_) | Self::Confirm(_) => ExitCode::FAILURE,
            Self::Usage(_) => ExitCode::from(2),
            Self::CheckFailed(_) => ExitCode::from(3),
        }
    }

    /// Writes the error as one `bazarr:` line, then a line per hint, and
    /// returns its exit status. A broken pipe prints nothing.
    pub(crate) fn report(&self, err: &mut impl Write) -> ExitCode {
        if let Self::Output(error) = self
            && error.kind() == io::ErrorKind::BrokenPipe
        {
            return ExitCode::SUCCESS;
        }
        let mut lines = vec![one_line(&self.to_string())];
        if let Self::Runtime(error) = self {
            lines.extend(hints(error).into_iter().map(|hint| format!("hint: {hint}")));
        }
        for line in lines {
            // There is no further reporting channel if stderr itself cannot
            // be written.
            if writeln!(err, "bazarr: {line}").is_err() {
                break;
            }
        }
        self.exit_code()
    }
}

impl From<Error> for CliError {
    fn from(error: Error) -> Self {
        // Core refused an argument, such as an upload that is not a readable
        // file, before it sent anything.
        if matches!(error, Error::InvalidInput { .. }) {
            return Self::Usage(error.public_message().into_owned());
        }
        Self::Runtime(error)
    }
}

impl From<Failure> for CliError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Input(message) => Self::Usage(message.into_owned()),
            Failure::Bazarr(error) => error.into(),
        }
    }
}

/// The public message, followed for a rejected request by Bazarr's own
/// text, which core has already capped, with the API key masked.
fn runtime_message(error: &Error) -> String {
    let message = error.public_message();
    if let Error::Api(api) = error
        && !api.message().is_empty()
    {
        return format!("{message}: {}", api.message());
    }
    message.into_owned()
}

fn hints(error: &Error) -> Vec<&'static str> {
    let mut hints = Vec::new();
    if error.is_not_found() {
        hints.push("list the resource to find valid ids");
    }
    if error.outcome_unknown() {
        hints.push("the request may have reached Bazarr; check before retrying");
    }
    if matches!(error, Error::Authentication) {
        hints.push("check the key passed with --api-key or set in BAZARR_API_KEY");
    }
    hints
}

/// Folds line breaks so each cause stays on its one line.
fn one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    let mut after_break = false;
    for ch in text.chars() {
        if matches!(ch, '\n' | '\r') {
            if !after_break {
                line.push(' ');
            }
            after_break = true;
        } else {
            line.push(ch);
            after_break = false;
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reported(error: &CliError) -> (String, ExitCode) {
        let mut err = Vec::new();
        let code = error.report(&mut err);
        (String::from_utf8_lossy(&err).into_owned(), code)
    }

    #[test]
    fn an_output_error_folds_line_breaks_into_one_line() {
        let (text, code) = reported(&CliError::Output(io::Error::other(
            "disk full\n\r\nretry later\rnow",
        )));
        assert_eq!(code, ExitCode::FAILURE);
        assert_eq!(text, "bazarr: writing output: disk full retry later now\n");
    }

    #[test]
    fn a_broken_pipe_succeeds_silently() {
        let (text, code) = reported(&CliError::Output(io::ErrorKind::BrokenPipe.into()));
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(text, "");
    }

    #[test]
    fn each_variant_has_its_documented_status() {
        for (error, code) in [
            (CliError::Usage("u".into()), 2),
            (CliError::Runtime(Error::Authentication), 1),
            (CliError::Output(io::Error::other("o")), 1),
            (CliError::CheckFailed("c".into()), 3),
            (CliError::Confirm("y".into()), 1),
        ] {
            assert_eq!(error.exit_code(), ExitCode::from(code), "{error}");
        }
    }

    #[test]
    fn a_not_found_error_hints_where_ids_come_from() {
        let (text, _) = reported(&CliError::Runtime(Error::NotFound {
            kind: "backup",
            id: "a.zip".to_owned(),
        }));
        assert_eq!(
            text,
            "bazarr: backup a.zip not found\nbazarr: hint: list the resource to find valid ids\n"
        );
    }
}
