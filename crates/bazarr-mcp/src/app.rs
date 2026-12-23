//! Server startup: completions, man pages, config, logging, then serve.

use std::fmt::Display;
use std::io::stderr;
use std::process::ExitCode;

use bazarr_core::BazarrClient;
use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use tracing_subscriber::EnvFilter;

use crate::commands::{completions, man};
use crate::config::ServerConfig;
use crate::log::resolve_log_level;
use crate::shared::{self, Args, Command};
use crate::stdio;

/// Runs the server binary: completions and man pages, or the MCP server over
/// stdio. A failure is one `bazarr-mcp: <message>` line on stderr and exit
/// status 1.
pub(crate) async fn run() -> ExitCode {
    // Dynamic completions: `COMPLETE=<shell> bazarr-mcp`. A no-op for normal runs; exits
    // the process when handling a completion request, so it must precede any stdout use.
    CompleteEnv::with_factory(Args::command).complete();

    match start(Args::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            report(message);
            ExitCode::FAILURE
        }
    }
}

/// Runs the command `args` names, returning the one-line message of a
/// failure.
async fn start(args: Args) -> Result<(), String> {
    // Static completion scripts need no config.
    if let Some(Command::Completions { shell }) = &args.command {
        completions::run(*shell, Args::command());
        return Ok(());
    }

    // Man pages need no config.
    if let Some(Command::Man { out_dir }) = &args.command {
        return man::run(Args::command(), out_dir).map_err(|error| error.to_string());
    }

    let mut config = ServerConfig::load(shared::config_overrides(&args))
        .map_err(|error| error.public_message().into_owned())?;
    shared::apply_cli_overrides(&mut config, &args);
    let client = BazarrClient::from_config(&config.core)
        .map_err(|error| error.public_message().into_owned())?;

    // Level precedence: `RUST_LOG` (via `try_from_default_env`) over an
    // explicit `-v`/`-q`, over the configured `log.level`, over `info`.
    let flag = args
        .verbosity
        .is_present()
        .then(|| args.verbosity.tracing_level_filter());
    let (level, warning) = resolve_log_level(flag, config.core.log.level.as_deref());
    if let Some(warning) = warning {
        report(warning);
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(format!(
            "bazarr_core={level},bazarr_mcp={level},rmcp={level}"
        ))
    });
    init_logging(filter)?;

    tracing::info!(read_only = config.mcp.read_only, "bazarr-mcp starting");

    stdio::serve(&config, client)
        .await
        .map_err(|error| error.to_string())
}

/// Installs the global log subscriber, which writes to stderr because stdout
/// carries the MCP protocol. Fails if the process already has one.
fn init_logging(filter: EnvFilter) -> Result<(), String> {
    tracing_subscriber::fmt()
        .with_writer(stderr)
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| format!("could not start logging: {error}"))
}

/// Writes one `bazarr-mcp: <message>` line to stderr.
#[expect(
    clippy::print_stderr,
    reason = "it runs before the tracing subscriber is installed or after the server \
              stopped, and stdout carries the MCP protocol"
)]
fn report(message: impl Display) {
    eprintln!("bazarr-mcp: {message}");
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::EnvFilter;

    use super::init_logging;

    #[test]
    fn a_second_log_subscriber_is_an_error_not_a_panic() {
        let _first = init_logging(EnvFilter::new("off"));

        let error = init_logging(EnvFilter::new("off")).unwrap_err();

        assert!(error.starts_with("could not start logging: "), "{error}");
    }
}
