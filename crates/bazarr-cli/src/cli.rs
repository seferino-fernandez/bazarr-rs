//! The `bazarr` clap command tree.

use crate::catalogue;
use crate::commands::completions;
use crate::output::OutputFormat;
use crate::views::Invocation;
use clap::{ArgMatches, CommandFactory, FromArgMatches, Parser, Subcommand};
use clap_verbosity_flag::{LogLevel, Verbosity, VerbosityFilter};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "bazarr",
    about = "Bazarr from the terminal",
    version,
    after_long_help = EXIT_CODES
)]
pub(crate) struct Cli {
    /// Output format; piping does not change it.
    #[arg(
        short,
        long,
        global = true,
        value_enum,
        default_value_t = OutputFormat::Table,
        help_heading = GLOBAL
    )]
    pub(crate) output: OutputFormat,

    // Core reads these variables and owns their precedence, so the help names
    // them in text: clap's `env` would read them a second time, from the
    // process rather than the injected environment.
    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Path to config.toml [env: BAZARR_CONFIG]"
    )]
    pub(crate) config: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Override the upstream base URL [env: BAZARR_BASE_URL]"
    )]
    pub(crate) base_url: Option<String>,

    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Override the API key [env: BAZARR_API_KEY, BAZARR_API_KEY_FILE]",
        long_help = "Override the API key [env: BAZARR_API_KEY, BAZARR_API_KEY_FILE]\n\n\
                     Prefer BAZARR_API_KEY, BAZARR_API_KEY_FILE or config to avoid exposing \
                     the key in process listings (e.g. ps)."
    )]
    pub(crate) api_key: Option<String>,

    /// Skip the confirmation prompt of destructive commands.
    ///
    /// Destructive commands ask on stderr and read the answer from stdin; unless
    /// both are a terminal, they refuse to run without this flag.
    #[arg(short = 'y', long, global = true, help_heading = GLOBAL)]
    pub(crate) yes: bool,

    #[command(flatten, next_help_heading = GLOBAL)]
    pub(crate) verbosity: Verbosity<LogLevels>,

    // Declared after the global options so the command tree is built with
    // them in place: each leaf's examples skip the options that take a value.
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// The exit status table `bazarr --help` ends with.
const EXIT_CODES: &str = "\
Exit codes:
  0  success, or stdout closed early (broken pipe)
  1  runtime error: configuration, transport, authentication or API error,
     or an interactive confirmation declined
  2  usage error, or a destructive command run non-interactively without --yes
  3  a check reported failure (system webhooks test)
  4  Bazarr accepted the write but has not done it yet;
     see `bazarr system jobs list`";

/// Help heading of the options every command accepts.
const GLOBAL: &str = "Global options";

/// The `-v`/`-q` levels: errors only by default, and help that names the
/// variable they override.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LogLevels;

impl LogLevel for LogLevels {
    fn default_filter() -> VerbosityFilter {
        VerbosityFilter::Error
    }

    fn verbose_help() -> Option<&'static str> {
        Some("Increase logging verbosity [env: BAZARR_LOG_LEVEL]")
    }

    fn verbose_long_help() -> Option<&'static str> {
        Some(
            "Increase logging verbosity [env: BAZARR_LOG_LEVEL]\n\n\
             -v warn, -vv info, -vvv debug, -vvvv trace. When passed, overrides \
             BAZARR_LOG_LEVEL and the configured log.level; otherwise that level \
             applies, defaulting to errors only. Place before the subcommand: \
             bazarr -v status. RUST_LOG overrides everything.",
        )
    }

    fn quiet_help() -> Option<&'static str> {
        Some("Decrease logging verbosity [env: BAZARR_LOG_LEVEL]")
    }

    fn quiet_long_help() -> Option<&'static str> {
        Some(
            "Decrease logging verbosity [env: BAZARR_LOG_LEVEL]\n\n\
             -q silences logging. When passed, overrides BAZARR_LOG_LEVEL and the \
             configured log.level. RUST_LOG overrides everything.",
        )
    }
}

/// Every top-level command: a catalogue operation or a local command.
pub(crate) enum Command {
    /// A leaf of the operation catalogue, parsed into its parameters.
    Operation(Box<dyn Invocation>),
    /// A command that needs no server.
    Local(Local),
}

/// The commands that run no Bazarr operation.
#[derive(Subcommand)]
pub(crate) enum Local {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: completions::CompletionShell,
    },
    /// Generate man pages for the CLI and all subcommands into `OUT_DIR`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: PathBuf,
    },
}

impl FromArgMatches for Command {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        match matches.subcommand_name() {
            Some(name) if Local::has_subcommand(name) => {
                Ok(Self::Local(Local::from_arg_matches(matches)?))
            }
            _ => Ok(Self::Operation(catalogue::invocation(matches)?)),
        }
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl Subcommand for Command {
    fn augment_subcommands(command: clap::Command) -> clap::Command {
        Local::augment_subcommands(catalogue::augment(command))
    }

    fn augment_subcommands_for_update(command: clap::Command) -> clap::Command {
        Self::augment_subcommands(command)
    }

    fn has_subcommand(name: &str) -> bool {
        catalogue::has_command(name) || Local::has_subcommand(name)
    }
}

/// Returns the CLI [`clap::Command`] tree for shell completion and documentation tools.
///
/// # Examples
///
/// ```
/// let cmd = bazarr_cli::command();
/// assert_eq!(cmd.get_name(), "bazarr");
/// assert!(cmd.find_subcommand("status").is_some());
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}
