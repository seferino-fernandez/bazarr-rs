//! The confirmation gate every destructive command passes before it sends a
//! request.
//!
//! Whether an operation is destructive is its catalogue [`Policy`]'s
//! decision. `--yes` skips the gate. Otherwise a
//! terminal on stdin is asked `Proceed? [y/N]` on stderr, and without a
//! terminal the command fails closed so a script never deletes anything it
//! did not opt into.

use std::io::Write;

use bazarr_catalog::Policy;

use crate::Input;
use crate::error::CliError;

/// The gate's decision, with the input (and its terminal fact) and prompt injected.
pub(crate) fn confirm_with(
    policy: Policy,
    description: &str,
    yes: bool,
    input: &mut (impl Input + ?Sized),
    prompt: &mut (impl Write + ?Sized),
) -> Result<(), CliError> {
    if yes || policy.destructive != Some(true) {
        return Ok(());
    }
    if !input.is_terminal() {
        return Err(CliError::Usage(format!(
            "{description} is destructive; pass --yes to run it non-interactively"
        )));
    }
    write!(prompt, "bazarr: about to {description}. Proceed? [y/N] ")
        .and_then(|()| prompt.flush())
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

    const POLICY: Policy = Policy::DELETE;
    const DESCRIPTION: &str = "empty the failed jobs queue";

    /// Runs the decision with `answer` as stdin; returns the result and the
    /// prompt written.
    fn run(yes: bool, is_terminal: bool, answer: &str) -> (Result<(), CliError>, String) {
        let mut input = Stdin::new(answer.as_bytes(), is_terminal);
        let mut prompt = Vec::new();
        let result = confirm_with(POLICY, DESCRIPTION, yes, &mut input, &mut prompt);
        (result, String::from_utf8(prompt).unwrap())
    }

    /// Stdin with a chosen terminal fact that records whether the gate read it.
    struct Stdin<'a> {
        data: &'a [u8],
        terminal: bool,
        read: bool,
    }

    impl<'a> Stdin<'a> {
        fn new(data: &'a [u8], terminal: bool) -> Self {
            Self {
                data,
                terminal,
                read: false,
            }
        }
    }

    impl std::io::Read for Stdin<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.read = true;
            self.data.read(buf)
        }
    }

    impl std::io::BufRead for Stdin<'_> {
        fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
            self.read = true;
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

    #[test]
    fn yes_proceeds_without_reading_input_or_prompting() {
        for is_terminal in [true, false] {
            let mut input = Stdin::new(b"", is_terminal);
            let mut prompt = Vec::new();
            confirm_with(POLICY, DESCRIPTION, true, &mut input, &mut prompt).unwrap();
            assert!(!input.read);
            assert_eq!(prompt, [] as [u8; 0]);
        }
    }

    #[test]
    fn non_destructive_operation_proceeds_without_reading_input_or_prompting() {
        for is_terminal in [true, false] {
            let mut input = Stdin::new(b"", is_terminal);
            let mut prompt = Vec::new();
            confirm_with(
                Policy::CLOSED_UPDATE,
                "set the language profile of series 5",
                false,
                &mut input,
                &mut prompt,
            )
            .unwrap();
            assert!(!input.read);
            assert_eq!(prompt, [] as [u8; 0]);
        }
    }

    #[test]
    fn terminal_yes_answers_proceed() {
        for answer in ["y\n", "yes\n", "Y\n", "YES\n", "  y  \n", "Yes"] {
            let (result, _) = run(false, true, answer);
            assert!(result.is_ok(), "{answer:?} should proceed");
        }
    }

    #[test]
    fn terminal_other_answers_abort() {
        for answer in ["\n", "n\n", "no\n", "yep\n", "sure\n", ""] {
            let (result, _) = run(false, true, answer);
            let error = result.expect_err(answer);
            assert_eq!(error.to_string(), "aborted; nothing was sent", "{answer:?}");
            assert_eq!(
                error.exit_code(),
                std::process::ExitCode::FAILURE,
                "{answer:?}"
            );
        }
    }

    #[test]
    fn terminal_prompt_names_the_operation_and_ends_with_the_question() {
        let (_, prompt) = run(false, true, "n\n");
        assert_eq!(
            prompt,
            "bazarr: about to empty the failed jobs queue. Proceed? [y/N] "
        );
        assert!(prompt.ends_with("Proceed? [y/N] "));
    }

    #[test]
    fn no_terminal_without_yes_fails_closed_without_reading_input() {
        let mut input = Stdin::new(b"", false);
        let mut prompt = Vec::new();
        let error = confirm_with(POLICY, DESCRIPTION, false, &mut input, &mut prompt).unwrap_err();
        assert_eq!(
            error.to_string(),
            "empty the failed jobs queue is destructive; pass --yes to run it non-interactively"
        );
        assert_eq!(error.exit_code(), std::process::ExitCode::from(2));
        assert!(!input.read);
        assert_eq!(prompt, [] as [u8; 0]);
    }
}
