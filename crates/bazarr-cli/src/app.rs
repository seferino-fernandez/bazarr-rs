//! The CLI entry points: parse, dispatch, and report.

use crate::cli::{Cli, Command, Local, LogLevels, command};
use crate::ctx::Ctx;
use crate::error::CliError;
use crate::handles::{Input, Output, Stdio};
use crate::log::{default_filter, resolve_log_level};
use crate::output;
use crate::output::{Outcome, OutputFormat, Presentation, Redactor, Status, TableWidth};
use bazarr_core::{Config, ConfigOverrides, SecretString};
use clap::Parser;
use clap_verbosity_flag::Verbosity;
use std::ffi::OsString;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::process::ExitCode;

use crate::commands::{completions, man};
use crate::views::Invocation;

/// Runs the CLI with caller-supplied arguments and [`Stdio`] handles.
///
/// The call builds its own current-thread Tokio runtime and must be made outside
/// another runtime's `block_on`. Output errors return failure, except broken
/// pipes, which return success silently. Tracing is the sole process-handle
/// exception: its global subscriber writes to process stderr because it must be
/// `'static`. Installing it again is harmless and preserves an existing subscriber.
///
/// # Examples
///
/// ```
/// use std::process::ExitCode;
/// use bazarr_cli::{Stdio, run};
///
/// let mut out = Vec::new();
/// let mut err = Vec::new();
/// let code = run(
///     ["bazarr", "completions", "bash"],
///     Stdio { out: &mut out, err: &mut err, stdin: &mut &b""[..] },
/// );
/// assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
/// assert!(String::from_utf8(out)?.contains("bazarr"));
/// assert!(err.is_empty());
/// # Ok::<(), std::string::FromUtf8Error>(())
/// ```
///
/// # Panics
///
/// Panics when a command requiring the Tokio runtime is run from within an
/// existing Tokio runtime context.
pub fn run<I, T>(argv: I, stdio: Stdio<'_, impl Output, impl Output, impl Input>) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_with_env(argv, &bazarr_core::env::SystemEnv, stdio)
}

/// Runs the CLI with an isolated [`Env`](bazarr_core::env::Env) source for
/// configuration variables.
///
/// This isolates configuration loading from the process environment. `RUST_LOG`
/// and HTTP proxy variables are still read from the process. Like [`run`], this
/// builds its own runtime and uses the process-wide tracing subscriber.
///
/// # Examples
///
/// ```
/// use std::process::ExitCode;
/// use bazarr_cli::{Stdio, run_with_env};
/// use bazarr_core::env::MapEnv;
///
/// let env = MapEnv::new();
/// let mut out = Vec::new();
/// let mut err = Vec::new();
/// let code = run_with_env(
///     ["bazarr", "--help"],
///     &env,
///     Stdio { out: &mut out, err: &mut err, stdin: &mut &b""[..] },
/// );
/// assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::SUCCESS));
/// assert!(String::from_utf8(out)?.contains("Usage: bazarr"));
/// assert!(err.is_empty());
/// # Ok::<(), std::string::FromUtf8Error>(())
/// ```
///
/// # Panics
///
/// Panics when a command requiring the Tokio runtime is run from within an
/// existing Tokio runtime context.
pub fn run_with_env<I, T>(
    argv: I,
    env: &impl bazarr_core::env::Env,
    stdio: Stdio<'_, impl Output, impl Output, impl Input>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_inner(argv, env, None, stdio)
}

/// Runs the CLI with an injected [`BazarrClient`](bazarr_core::BazarrClient)
/// and isolated [`Env`](bazarr_core::env::Env).
///
/// Configuration still loads for the log level. The `--base-url` and `--api-key`
/// overrides are ignored because dispatch uses `client` instead of building one.
/// Like [`run_with_env`], this builds its own runtime and uses the process-wide
/// tracing subscriber.
///
/// # Panics
///
/// Panics when a command requiring the Tokio runtime is run from within an
/// existing Tokio runtime context.
pub fn run_with_client<I, T>(
    argv: I,
    env: &impl bazarr_core::env::Env,
    client: bazarr_core::BazarrClient,
    stdio: Stdio<'_, impl Output, impl Output, impl Input>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_inner(argv, env, Some(client), stdio)
}

fn run_inner<I, T>(
    argv: I,
    env: &impl bazarr_core::env::Env,
    client: Option<bazarr_core::BazarrClient>,
    stdio: Stdio<'_, impl Output, impl Output, impl Input>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let Stdio { out, err, stdin } = stdio;
    let cli = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) => {
            let code = ExitCode::from(u8::try_from(error.exit_code()).unwrap_or(2));
            let result = if error.use_stderr() {
                write_parse_error(err, &error)
            } else {
                write_parse_error(out, &error)
            };
            return match result {
                Ok(()) => code,
                Err(write_error) => CliError::Output(write_error).report(err),
            };
        }
    };
    let width = if out.is_terminal() {
        TableWidth::Auto
    } else {
        TableWidth::Full
    };
    let color = out.color();
    let (outcome, format, used_client) = match execute(cli, env, client, err, stdin) {
        Ok(Some(executed)) => executed,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => return error.report(err),
    };
    let mut out = BufWriter::new(out);
    let presentation = Presentation {
        redactor: Redactor::new(used_client.as_ref()),
        format,
        width,
        color,
    };
    let written = output::emit(&outcome, presentation, &mut out).and_then(|()| out.flush());
    // Do not let BufWriter's drop retry a failed write or flush.
    let (_handle, _pending) = out.into_parts();
    if let Err(error) = written {
        return CliError::Output(error).report(err);
    }
    // Stdout is flushed, so whatever follows lands after the result.
    match outcome.status() {
        Status::Done => ExitCode::SUCCESS,
        Status::Queued => {
            // There is no further reporting channel if stderr itself cannot
            // be written.
            if let Err(_write_error) =
                writeln!(err, "bazarr: note: queued; check `bazarr system jobs list`")
            {}
            ExitCode::from(4)
        }
        Status::Failed(error) => error.report(err),
    }
}

fn write_parse_error(out: &mut impl Output, error: &clap::Error) -> io::Result<()> {
    let rendered = error.render();
    let text = if out.color() {
        rendered.ansi().to_string()
    } else {
        rendered.to_string()
    };
    let mut out = BufWriter::new(out);
    let result = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    let (_handle, _pending) = out.into_parts();
    result
}

/// The parsed command's outcome, the format to render it in and the client
/// that ran it, or `None` when the command wrote its own result.
type Executed = Option<(Outcome, OutputFormat, Option<bazarr_core::BazarrClient>)>;

/// Rejects a format a local command cannot honour, before it runs.
fn script_format(format: OutputFormat, command: &str) -> Result<(), CliError> {
    match format {
        OutputFormat::Table => Ok(()),
        OutputFormat::Json | OutputFormat::Csv => Err(CliError::Usage(format!(
            "`{command}` writes a script or man pages, not data; drop `--output`"
        ))),
    }
}

/// Runs the parsed command. Only an operation builds the Tokio runtime.
fn execute(
    cli: Cli,
    env: &impl bazarr_core::env::Env,
    client: Option<bazarr_core::BazarrClient>,
    err: &mut impl Output,
    stdin: &mut impl Input,
) -> Result<Executed, CliError> {
    let format = cli.output;
    let session = Session {
        client,
        config: cli.config,
        base_url: cli.base_url,
        api_key: cli.api_key,
        yes: cli.yes,
        verbosity: cli.verbosity,
    };
    match cli.command {
        Command::Local(Local::Completions { shell }) => {
            script_format(format, "completions")?;
            Ok(Some((completions::run(shell, command()), format, None)))
        }
        Command::Local(Local::Man { out_dir }) => {
            script_format(format, "man")?;
            man::run(command(), &out_dir).map_err(CliError::Output)?;
            Ok(None)
        }
        Command::Operation(invocation) => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|error| CliError::Runtime(error.into()))?;
            let (outcome, used_client) =
                runtime.block_on(dispatch(invocation, session, env, err, stdin))?;
            Ok(Some((outcome, format, used_client)))
        }
    }
}

/// What an operation runs with besides its streams: the injected client, if
/// any, and the global options.
struct Session {
    client: Option<bazarr_core::BazarrClient>,
    config: Option<std::path::PathBuf>,
    base_url: Option<String>,
    api_key: Option<String>,
    yes: bool,
    verbosity: Verbosity<LogLevels>,
}

async fn dispatch(
    invocation: Box<dyn Invocation>,
    session: Session,
    env: &impl bazarr_core::env::Env,
    err: &mut impl Output,
    stdin: &mut impl Input,
) -> Result<(Outcome, Option<bazarr_core::BazarrClient>), CliError> {
    // An injected client already carries its connection, so the connection
    // flags are dropped rather than validated.
    let builds_client = session.client.is_none();
    let overrides = ConfigOverrides {
        config: session.config,
        base_url: session.base_url.filter(|_| builds_client),
        api_key: session
            .api_key
            .as_deref()
            .filter(|_| builds_client)
            .map(SecretString::from),
    };
    let config = Config::load_with_env(overrides, env)?;
    init_tracing(session.verbosity, &config, err)?;

    let client = if let Some(client) = session.client {
        client
    } else {
        bazarr_core::BazarrClient::from_config(&config)?
    };

    let mut ctx = Ctx {
        client,
        yes: session.yes,
        stdin,
        err,
    };
    let outcome = invocation.run(&mut ctx).await?;
    Ok((outcome, Some(ctx.client)))
}

fn init_tracing(
    verbosity: Verbosity<LogLevels>,
    config: &Config,
    err: &mut impl Output,
) -> Result<(), CliError> {
    // Default level precedence: explicit `-v`/`-q` overrides `BAZARR_LOG_LEVEL` /
    // config `log.level`, which overrides errors only; `RUST_LOG` (via
    // `try_from_default_env`) still overrides everything.
    let flag = verbosity
        .is_present()
        .then(|| verbosity.tracing_level_filter());
    let (level, warning) = resolve_log_level(flag, config.log.level.as_deref());
    if let Some(warning) = warning {
        writeln!(err, "{warning}").map_err(CliError::Output)?;
    }
    let _subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_filter(level))),
        )
        .with_writer(io::stderr)
        // An explicit `with_ansi` replaces the subscriber's own `NO_COLOR` check.
        .with_ansi(
            io::stderr().is_terminal()
                && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
        )
        .try_init();
    Ok(())
}
