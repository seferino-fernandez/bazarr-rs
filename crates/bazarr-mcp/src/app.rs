//! Server startup: completions, man pages, config, logging, then serve.

use std::fmt::Display;
use std::io::{IsTerminal, Write, stderr, stdout};
use std::process::ExitCode;

use bazarr_core::BazarrClient;
use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use tracing_subscriber::EnvFilter;

use crate::commands::{completions, man};
use crate::config::ServerConfig;
use crate::log::{resolve_filter, resolve_log_level};
use crate::shared::{self, Args, Command};
use crate::stdio;

/// Runs the server binary: completions and man pages, or the MCP server over
/// stdio. A failure is one `bazarr-mcp: <message>` line on stderr and exit
/// status 1.
pub(crate) fn run() -> ExitCode {
    // Dynamic completions: `COMPLETE=<shell> bazarr-mcp`. A no-op for normal runs; exits
    // the process when handling a completion request, so it must precede any stdout use.
    CompleteEnv::with_factory(Args::command).complete();

    match block_on(start(Args::parse())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            report(message);
            ExitCode::FAILURE
        }
    }
}

/// Runs `future` on a Tokio runtime of its own, and returns without waiting
/// for blocking work the future gave up on. A read of standard input is such
/// work: a server that failed must exit even though its client keeps the pipe
/// open.
fn block_on(future: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("could not start the async runtime: {error}"))?;
    let result = runtime.block_on(future);
    runtime.shutdown_background();
    result
}

/// Runs the command `args` names, returning the one-line message of a
/// failure.
async fn start(args: Args) -> Result<(), String> {
    // Static completion scripts need no config.
    if let Some(Command::Completions { shell }) = &args.command {
        return completions::run(*shell, Args::command(), &mut stdout())
            .map_err(|error| format!("could not write the completion script: {error}"));
    }

    // Man pages need no config.
    if let Some(Command::Man { out_dir }) = &args.command {
        return man::run(Args::command(), out_dir).map_err(|error| {
            format!(
                "could not write man pages to {}: {error}",
                out_dir.display()
            )
        });
    }

    let mut config = ServerConfig::load(shared::config_overrides(&args))
        .map_err(|error| error.public_message().into_owned())?;
    shared::apply_cli_overrides(&mut config, &args);
    let client = BazarrClient::from_config(&config.core)
        .map_err(|error| error.public_message().into_owned())?;

    // Level precedence: `RUST_LOG` over an explicit `-v`/`-q`, over the
    // configured `log.level`, over `info`.
    let flag = args
        .verbosity
        .is_present()
        .then(|| args.verbosity.tracing_level_filter());
    let (level, level_warning) = resolve_log_level(flag, config.core.log.level.as_deref());
    let rust_log = std::env::var_os(EnvFilter::DEFAULT_ENV);
    let (filter, filter_warning) = resolve_filter(rust_log.as_deref(), level);
    for warning in level_warning.iter().chain(&filter_warning) {
        report(warning);
    }
    init_logging(filter)?;

    tracing::info!(read_only = config.mcp.read_only, "bazarr-mcp starting");

    stdio::serve(&config, client)
        .await
        .map_err(|error| error.to_string())
}

/// Installs the global log subscriber, which writes to stderr because stdout
/// carries the MCP protocol, in colour only when a person reads it on a
/// terminal. Fails if the process already has one.
fn init_logging(filter: EnvFilter) -> Result<(), String> {
    let colour =
        stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
    tracing_subscriber::fmt()
        .with_writer(stderr)
        .with_ansi(colour)
        // Reporting a failed write panics when stderr is what failed.
        .log_internal_errors(false)
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| format!("could not start logging: {error}"))
}

/// Writes one `bazarr-mcp: <message>` line to stderr. A failure is dropped:
/// stdout carries the MCP protocol, so there is nowhere else to report it.
fn report(message: impl Display) {
    if let Err(_write_error) = writeln!(stderr(), "bazarr-mcp: {message}") {}
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use tracing_subscriber::EnvFilter;

    use super::{block_on, init_logging};

    #[test]
    fn a_failed_server_does_not_wait_for_a_stuck_blocking_read() {
        let (release, released) = mpsc::channel::<()>();
        let (finish, finished) = mpsc::channel();
        let result = block_on(async move {
            tokio::task::spawn_blocking(move || {
                let _timed_out = released.recv_timeout(Duration::from_secs(5)).is_err();
                finish.send(())
            });
            Err("the server stopped".to_owned())
        });
        assert_eq!(result, Err("the server stopped".to_owned()));
        assert_eq!(finished.try_recv(), Err(mpsc::TryRecvError::Empty));
        drop(release);
    }

    #[test]
    fn a_second_log_subscriber_is_an_error_not_a_panic() {
        let _first = init_logging(EnvFilter::new("off"));

        let error = init_logging(EnvFilter::new("off")).unwrap_err();

        assert!(error.starts_with("could not start logging: "), "{error}");
    }
}
