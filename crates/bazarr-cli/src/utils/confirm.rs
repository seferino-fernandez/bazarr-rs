//! The confirmation gate every destructive command passes before it sends a
//! request.
//!
//! Whether an operation is destructive is its catalogue [`Policy`]'s
//! decision. `--yes` skips the gate. Otherwise stderr asks `Proceed? [y/N]`
//! and stdin answers. Unless both are terminals the command fails closed, so
//! a script never deletes anything it did not opt into and no one waits on a
//! question that went to a file.

use bazarr_catalog::Policy;

use crate::error::CliError;
use crate::{Input, Output};

/// The gate's decision, with both streams and their terminal facts injected.
pub(crate) fn confirm_with(
    policy: Policy,
    description: &str,
    yes: bool,
    input: &mut (impl Input + ?Sized),
    stderr: &mut (impl Output + ?Sized),
) -> Result<(), CliError> {
    if yes || !policy.is_destructive() {
        return Ok(());
    }
    if !input.is_terminal() || !stderr.is_terminal() {
        return Err(CliError::Usage(format!(
            "{description} is destructive; pass --yes to run it non-interactively"
        )));
    }
    write!(stderr, "bazarr: about to {description}. Proceed? [y/N] ")
        .and_then(|()| stderr.flush())
        .map_err(|error| CliError::Confirm(format!("writing the confirmation prompt: {error}")))?;
    let mut answer = String::new();
    input
        .read_line(&mut answer)
        .map_err(|error| CliError::Confirm(format!("reading the confirmation answer: {error}")))?;
    let answer = answer.trim();
    if answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes") {
        Ok(())
    } else {
        Err(CliError::Confirm("aborted; nothing was sent".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, BufRead, Read, Write};

    const POLICY: Policy = Policy::DELETE;
    const DESCRIPTION: &str = "empty the failed jobs queue";

    /// Stdin with a chosen terminal fact that records whether the gate read it.
    struct Stdin<'a> {
        data: &'a [u8],
        terminal: bool,
        broken: bool,
        read: bool,
    }

    impl<'a> Stdin<'a> {
        fn new(data: &'a [u8], terminal: bool) -> Self {
            Self {
                data,
                terminal,
                broken: false,
                read: false,
            }
        }
    }

    impl Read for Stdin<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut available = self.fill_buf()?;
            let amount = available.read(buf)?;
            self.consume(amount);
            Ok(amount)
        }
    }

    impl BufRead for Stdin<'_> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.read = true;
            if self.broken {
                return Err(io::Error::other("injected failure"));
            }
            self.data.fill_buf()
        }

        fn consume(&mut self, amount: usize) {
            self.data.consume(amount);
        }
    }

    impl Input for Stdin<'_> {
        fn is_terminal(&self) -> bool {
            self.terminal
        }
    }

    /// Stderr with a chosen terminal fact that records what the gate wrote.
    struct Stderr {
        written: Vec<u8>,
        terminal: bool,
        broken: bool,
    }

    impl Stderr {
        fn new(terminal: bool) -> Self {
            Self {
                written: Vec::new(),
                terminal,
                broken: false,
            }
        }
    }

    impl Write for Stderr {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.broken {
                return Err(io::Error::other("injected failure"));
            }
            self.written.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Output for Stderr {
        fn is_terminal(&self) -> bool {
            self.terminal
        }
    }

    /// The gate's decision and what it did to reach it.
    struct Decision {
        result: Result<(), CliError>,
        read: bool,
        prompt: String,
    }

    fn decide(policy: Policy, yes: bool, mut stdin: Stdin<'_>, mut stderr: Stderr) -> Decision {
        let result = confirm_with(policy, DESCRIPTION, yes, &mut stdin, &mut stderr);
        Decision {
            result,
            read: stdin.read,
            prompt: String::from_utf8(stderr.written).unwrap(),
        }
    }

    /// Answers the gate's question on a terminal.
    fn answer(text: &str) -> Decision {
        let stdin = Stdin::new(text.as_bytes(), true);
        decide(POLICY, false, stdin, Stderr::new(true))
    }

    #[test]
    fn yes_proceeds_without_reading_input_or_prompting() {
        for terminal in [true, false] {
            let stdin = Stdin::new(b"", terminal);
            let decision = decide(POLICY, true, stdin, Stderr::new(terminal));
            decision.result.unwrap();
            assert!(!decision.read, "terminal: {terminal}");
            assert_eq!(decision.prompt, "", "terminal: {terminal}");
        }
    }

    #[test]
    fn non_destructive_operation_proceeds_without_reading_input_or_prompting() {
        for terminal in [true, false] {
            let stdin = Stdin::new(b"", terminal);
            let decision = decide(Policy::CLOSED_UPDATE, false, stdin, Stderr::new(terminal));
            decision.result.unwrap();
            assert!(!decision.read, "terminal: {terminal}");
            assert_eq!(decision.prompt, "", "terminal: {terminal}");
        }
    }

    #[test]
    fn terminal_yes_answers_proceed() {
        for text in ["y\n", "yes\n", "Y\n", "YES\n", "  y  \n", "Yes"] {
            assert!(answer(text).result.is_ok(), "{text:?} should proceed");
        }
    }

    #[test]
    fn terminal_other_answers_abort() {
        for text in ["\n", "n\n", "no\n", "yep\n", "sure\n", ""] {
            let error = answer(text).result.expect_err(text);
            assert_eq!(error.to_string(), "aborted; nothing was sent", "{text:?}");
            assert_eq!(
                error.exit_code(),
                std::process::ExitCode::FAILURE,
                "{text:?}"
            );
        }
    }

    #[test]
    fn terminal_prompt_names_the_operation_and_ends_with_the_question() {
        assert_eq!(
            answer("n\n").prompt,
            "bazarr: about to empty the failed jobs queue. Proceed? [y/N] "
        );
    }

    #[test]
    fn a_question_nobody_can_see_or_answer_fails_closed() {
        for (stdin, stderr) in [(false, true), (true, false), (false, false)] {
            let decision = decide(
                POLICY,
                false,
                Stdin::new(b"y\n", stdin),
                Stderr::new(stderr),
            );
            let terminals = format!("terminals: stdin {stdin}, stderr {stderr}");
            let error = decision.result.expect_err(&terminals);
            assert_eq!(
                error.to_string(),
                "empty the failed jobs queue is destructive; pass --yes to run it \
                 non-interactively",
                "{terminals}"
            );
            assert_eq!(
                error.exit_code(),
                std::process::ExitCode::from(2),
                "{terminals}"
            );
            assert!(!decision.read, "{terminals}");
            assert_eq!(decision.prompt, "", "{terminals}");
        }
    }

    #[test]
    fn a_question_that_cannot_be_written_does_not_proceed() {
        let mut stderr = Stderr::new(true);
        stderr.broken = true;
        let decision = decide(POLICY, false, Stdin::new(b"y\n", true), stderr);
        let error = decision.result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "writing the confirmation prompt: injected failure"
        );
        assert_eq!(error.exit_code(), std::process::ExitCode::FAILURE);
        assert!(!decision.read);
    }

    #[test]
    fn an_answer_that_cannot_be_read_does_not_proceed() {
        let mut stdin = Stdin::new(b"y\n", true);
        stdin.broken = true;
        let decision = decide(POLICY, false, stdin, Stderr::new(true));
        let error = decision.result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "reading the confirmation answer: injected failure"
        );
        assert_eq!(error.exit_code(), std::process::ExitCode::FAILURE);
    }
}
