#![doc = include_str!("../README.md")]

use std::io;
use std::process::ExitCode;

use clap_complete::CompleteEnv;

fn main() -> ExitCode {
    // Completion protocol runs first and may terminate the process itself.
    CompleteEnv::with_factory(bazarr_cli::command).complete();
    let stdio = bazarr_cli::Stdio {
        out: &mut io::stdout().lock(),
        err: &mut io::stderr().lock(),
        stdin: &mut io::stdin().lock(),
    };
    bazarr_cli::run(std::env::args_os(), stdio)
}
