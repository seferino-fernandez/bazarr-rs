//! The CLI entry points: parse, dispatch, and report.

use crate::cli::{Cli, Command, Local, LogLevels, command};
use crate::ctx::Ctx;
use crate::error::CliError;
use crate::handles::{Input, Output, Stdio};
use crate::log::{resolve_filter, resolve_log_level};
use crate::output;
use crate::output::{Outcome, OutputFormat, Presentation, Status, TableWidth};
use bazarr_core::{Config, ConfigOverrides, SecretString};
use clap::Parser;
use clap_verbosity_flag::Verbosity;
use std::ffi::OsString;
use std::io::{self, BufWriter, IsTerminal, Write};
use std::process::ExitCode;
use tracing_subscriber::EnvFilter;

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
            if error.use_stderr() {
                // The arguments are wrong whether or not anyone can read why.
                if let Err(_write_error) = write_parse_error(err, &error) {}
                return code;
            }
            return match write_parse_error(out, &error) {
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
    let (outcome, format) = match execute(cli, env, client, err, stdin) {
        Ok(Some(executed)) => executed,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => return error.report(err),
    };
    let mut out = BufWriter::new(out);
    let presentation = Presentation {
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
            note(
                err,
                "bazarr: note: accepted, not done yet; see `bazarr system jobs list`",
            );
            ExitCode::from(4)
        }
        Status::Failed(error) => error.report(err),
    }
}

/// Writes `line` to stderr. A failure is dropped: there is no further channel
/// to report it on, and it must not stop the command or change its status.
fn note(err: &mut impl Write, line: &str) {
    if let Err(_write_error) = writeln!(err, "{line}") {}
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

/// The parsed command's outcome and the format to render it in, or `None`
/// when the command wrote its own result.
type Executed = Option<(Outcome, OutputFormat)>;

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
            Ok(Some((completions::run(shell, command()), format)))
        }
        Command::Local(Local::Man { out_dir }) => {
            script_format(format, "man")?;
            man::run(command(), &out_dir).map_err(CliError::Output)?;
            Ok(None)
        }
        Command::Operation(invocation) => {
            let outcome = block_on(dispatch(invocation, session, env, err, stdin))?;
            Ok(Some((outcome, format)))
        }
    }
}

/// Runs `future` on a Tokio runtime of its own, and returns without waiting
/// for blocking work the future gave up on. A DNS lookup is such work: it can
/// hang long after the connect timeout ended the request.
fn block_on<T>(future: impl Future<Output = Result<T, CliError>>) -> Result<T, CliError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Runtime(error.into()))?;
    let result = runtime.block_on(future);
    runtime.shutdown_background();
    result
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
) -> Result<Outcome, CliError> {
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
    init_tracing(session.verbosity, &config, err);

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
    invocation.run(&mut ctx).await
}

fn init_tracing(verbosity: Verbosity<LogLevels>, config: &Config, err: &mut impl Output) {
    // Default level precedence: explicit `-v`/`-q` overrides `BAZARR_LOG_LEVEL` /
    // config `log.level`, which overrides errors only; `RUST_LOG` overrides
    // everything.
    let flag = verbosity
        .is_present()
        .then(|| verbosity.tracing_level_filter());
    let (level, level_warning) = resolve_log_level(flag, config.log.level.as_deref());
    let rust_log = std::env::var_os(EnvFilter::DEFAULT_ENV);
    let (filter, filter_warning) = resolve_filter(rust_log.as_deref(), level);
    for warning in level_warning.iter().chain(&filter_warning) {
        note(err, warning);
    }
    let _subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        // Reporting a failed write panics when stderr is what failed.
        .log_internal_errors(false)
        // An explicit `with_ansi` replaces the subscriber's own `NO_COLOR` check.
        .with_ansi(
            io::stderr().is_terminal()
                && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
        )
        .try_init();
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::block_on;
    use crate::error::CliError;

    #[test]
    fn a_failed_run_does_not_wait_for_a_stuck_blocking_task() {
        let (release, released) = mpsc::channel::<()>();
        let (finish, finished) = mpsc::channel();
        let result: Result<(), CliError> = block_on(async move {
            tokio::task::spawn_blocking(move || {
                let _timed_out = released.recv_timeout(Duration::from_secs(5)).is_err();
                finish.send(())
            });
            Err(CliError::Usage("the request timed out".to_owned()))
        });
        assert!(result.is_err());
        assert_eq!(finished.try_recv(), Err(mpsc::TryRecvError::Empty));
        drop(release);
    }
}
