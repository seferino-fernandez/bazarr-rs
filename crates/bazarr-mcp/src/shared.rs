//! Defines CLI arguments and turns them into configuration overrides.

use bazarr_core::{ConfigOverrides, SecretString};
use clap::{Parser, Subcommand};
use clap_verbosity_flag::{InfoLevel, Verbosity};

use crate::commands::completions::CompletionShell;

use crate::config::ServerConfig;

/// How destructive tools are confirmed, shown after the options.
const CONFIRMATION_HELP: &str = "\
Destructive tools ([mcp] confirm_destructive, env BAZARR_MCP_CONFIRM_DESTRUCTIVE):
  auto (default)  ask clients that support form elicitation; run for the others
  require         ask clients that support form elicitation; refuse the others
  off             never ask";

/// CLI arguments for the MCP server.
#[derive(Parser)]
#[command(
    name = "bazarr-mcp",
    about = "MCP server exposing the Bazarr API",
    version,
    after_help = CONFIRMATION_HELP
)]
pub(crate) struct Args {
    /// Optional subcommand. When omitted, the MCP server runs.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Path to config.toml.
    #[arg(long, value_name = "PATH")]
    pub config: Option<std::path::PathBuf>,

    /// Logging verbosity, counted from `info`: `-v` debug, `-vv` trace; `-q`
    /// warn, `-qq` error, `-qqq` off. When passed, overrides the configured
    /// `log.level`; otherwise that level applies, defaulting to `info`.
    /// `RUST_LOG` still overrides everything.
    #[command(flatten)]
    pub verbosity: Verbosity<InfoLevel>,

    /// Override the upstream base URL.
    #[arg(long)]
    pub base_url: Option<String>,

    /// Expose and allow only read-only tools. Overrides environment and config settings.
    #[arg(long)]
    pub read_only: bool,

    /// Override the API key.
    #[arg(long)]
    pub api_key: Option<String>,
}

/// Subcommands for the MCP server binary.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: CompletionShell,
    },
    /// Generate man pages for the server and all subcommands into `OUT_DIR`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: std::path::PathBuf,
    },
}

/// Builds the core overrides from `--config`, `--base-url` and `--api-key`.
pub(crate) fn config_overrides(args: &Args) -> ConfigOverrides {
    ConfigOverrides {
        config: args.config.clone(),
        base_url: args.base_url.clone(),
        api_key: args.api_key.as_deref().map(SecretString::from),
    }
}

/// Applies the `--read-only` flag to a loaded [`ServerConfig`].
pub(crate) fn apply_cli_overrides(config: &mut ServerConfig, args: &Args) {
    if args.read_only {
        config.mcp.read_only = true;
    }
}

#[cfg(test)]
mod tests {
    use tracing::level_filters::LevelFilter;

    use super::*;

    #[test]
    fn each_verbose_or_quiet_flag_steps_away_from_info() {
        for (flag, level) in [
            ("-v", LevelFilter::DEBUG),
            ("-vv", LevelFilter::TRACE),
            ("-q", LevelFilter::WARN),
            ("-qq", LevelFilter::ERROR),
            ("-qqq", LevelFilter::OFF),
        ] {
            let args = Args::try_parse_from(["bazarr-mcp", flag]).unwrap();
            assert_eq!(args.verbosity.tracing_level_filter(), level, "{flag}");
        }
    }

    #[test]
    fn read_only_flag_overrides_false() {
        let args = Args::try_parse_from(["bazarr-mcp", "--read-only"]).unwrap();
        let mut config = ServerConfig::default();
        assert!(!config.mcp.read_only);
        apply_cli_overrides(&mut config, &args);
        assert!(config.mcp.read_only);
    }

    #[test]
    fn absent_read_only_flag_preserves_config() {
        let args = Args::try_parse_from(["bazarr-mcp"]).unwrap();
        for enabled in [false, true] {
            let mut config = ServerConfig::default();
            config.mcp.read_only = enabled;
            apply_cli_overrides(&mut config, &args);
            assert_eq!(config.mcp.read_only, enabled, "config: {enabled}");
        }
    }
}
