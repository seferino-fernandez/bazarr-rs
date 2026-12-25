//! Server configuration: core client config + MCP-specific settings.
//!
//! [`ServerConfig`] embeds the core [`Config`] and adds an [`McpConfig`] for
//! the MCP tool handler. Both are loaded from the same `config.toml`: core
//! fields at the top level, MCP fields under `[mcp]`. Environment overrides use
//! the `BAZARR_MCP_*` prefix.

use bazarr_core::env::{Env, SystemEnv, env_non_empty, env_non_empty_bool, env_non_empty_u64};
use bazarr_core::{Config, ConfigOverrides, Error};
use serde::Deserialize;

const ENV_MCP_READ_ONLY: &str = "BAZARR_MCP_READ_ONLY";
const ENV_MCP_CONFIRM_DESTRUCTIVE: &str = "BAZARR_MCP_CONFIRM_DESTRUCTIVE";
const ENV_MCP_MAX_RESPONSE_BYTES: &str = "BAZARR_MCP_MAX_RESPONSE_BYTES";

/// Describes the values [`ConfirmDestructive`] accepts from the environment.
const EXPECTED_CONFIRM_DESTRUCTIVE: &str = "auto, require or off (case-insensitive, trimmed)";

/// Default cap on a tool result's size, the whole serialized result in bytes:
/// 65536, small enough to keep one result from flooding a model's context.
const DEFAULT_MAX_RESPONSE_BYTES: usize = 64 * 1024;

/// When destructive tools ask the client for confirmation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConfirmDestructive {
    /// Confirm when the client can elicit a form, otherwise run.
    #[default]
    Auto,
    /// Confirm when the client can elicit a form, otherwise refuse.
    Require,
    /// Never confirm.
    Off,
}

impl ConfirmDestructive {
    /// Parses the environment spelling of a mode.
    fn from_env(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "require" => Some(Self::Require),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// MCP-server-specific settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct McpConfig {
    /// Expose and allow only tools advertised as read-only.
    pub read_only: bool,
    /// When destructive tools ask the client for confirmation.
    pub confirm_destructive: ConfirmDestructive,
    /// Maximum size of a read-only tool's result: the whole result serialized
    /// as JSON, in bytes. A larger result is replaced with a
    /// `response_too_large` tool error. A write's result is never replaced.
    /// Defaults to 65536.
    pub max_response_bytes: usize,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            read_only: false,
            confirm_destructive: ConfirmDestructive::default(),
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}

/// Full server configuration.
#[derive(Debug, Clone, Default)]
pub(crate) struct ServerConfig {
    /// Upstream API client config.
    pub core: Config,
    /// MCP server settings.
    pub mcp: McpConfig,
}

/// Picks the `[mcp]` table out of the configuration file; core fields are
/// parsed by [`Config`].
#[derive(Debug, Default, Deserialize)]
struct McpConfigFile {
    #[serde(default)]
    mcp: McpConfig,
}

impl ServerConfig {
    /// Loads core config + `[mcp]` from one read of the configuration file,
    /// layering env and then `overrides` over them.
    ///
    /// Reads environment variables from the real process environment via
    /// [`SystemEnv`]. For test injection, see [`ServerConfig::load_with_env`].
    ///
    /// # Errors
    ///
    /// Returns an error when the configuration file cannot be read or parsed,
    /// or a core or MCP environment variable is invalid.
    pub(crate) fn load(overrides: ConfigOverrides) -> bazarr_core::Result<Self> {
        Self::load_with_env(overrides, &SystemEnv)
    }

    /// Like [`ServerConfig::load`], but reads env vars from the given [`Env`].
    ///
    /// # Errors
    ///
    /// Returns an error when the configuration file cannot be read or parsed,
    /// or a core or MCP environment variable is invalid.
    pub(crate) fn load_with_env(
        overrides: ConfigOverrides,
        env: &impl Env,
    ) -> bazarr_core::Result<Self> {
        let (core, McpConfigFile { mut mcp }) =
            Config::load_with_extension(overrides, env, &["mcp"])?;
        apply_mcp_env(&mut mcp, env).map_err(Error::Config)?;
        Ok(Self { core, mcp })
    }
}

fn apply_mcp_env(
    mcp: &mut McpConfig,
    env: &impl Env,
) -> Result<(), bazarr_core::error::ConfigError> {
    if let Some(read_only) = env_non_empty_bool(env, ENV_MCP_READ_ONLY)? {
        mcp.read_only = read_only;
    }
    if let Some(value) = env_non_empty(env, ENV_MCP_CONFIRM_DESTRUCTIVE)? {
        mcp.confirm_destructive = ConfirmDestructive::from_env(&value).ok_or(
            bazarr_core::error::ConfigError::InvalidEnv {
                var: ENV_MCP_CONFIRM_DESTRUCTIVE,
                expected: EXPECTED_CONFIRM_DESTRUCTIVE,
            },
        )?;
    }
    if let Some(bytes) = env_non_empty_u64(env, ENV_MCP_MAX_RESPONSE_BYTES)? {
        // Saturate rather than truncate on 32-bit targets: an absurdly large cap
        // becomes effectively unbounded.
        mcp.max_response_bytes = usize::try_from(bytes).unwrap_or(usize::MAX);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazarr_core::env::MapEnv;
    use bazarr_core::{ExposeSecret, SecretString, error::ConfigError};
    use std::assert_matches;
    use std::path::Path;

    fn at(path: &Path) -> ConfigOverrides {
        ConfigOverrides {
            config: Some(path.to_path_buf()),
            ..ConfigOverrides::default()
        }
    }

    /// Keeps the developer's own config file out of a test.
    fn empty_config() -> ConfigOverrides {
        at(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/it/empty.toml"
        )))
    }

    /// Loads a configuration file holding `text` with no environment.
    fn load_text(text: &str) -> bazarr_core::Result<ServerConfig> {
        let dir = crate::test_support::TempDir::new();
        let path = dir.write("config.toml", text);
        ServerConfig::load_with_env(at(&path), &MapEnv::new())
    }

    fn invalid_env_var(error: &Error) -> &'static str {
        let Error::Config(ConfigError::InvalidEnv { var, .. }) = error else {
            panic!("expected an invalid variable, got {error:?}");
        };
        var
    }

    #[test]
    fn api_key_override_wins_without_opening_the_env_key_file() {
        let overrides = ConfigOverrides {
            api_key: Some(SecretString::from("cli-key")),
            ..empty_config()
        };
        let env = MapEnv::new().with("BAZARR_API_KEY_FILE", "/nonexistent");
        let config = ServerConfig::load_with_env(overrides, &env).unwrap();
        assert_eq!(
            config
                .core
                .api_key
                .as_ref()
                .map(ExposeSecret::expose_secret),
            Some("cli-key")
        );
    }

    #[test]
    fn mcp_table_and_core_fields_come_from_one_file() {
        let config = load_text(
            "api_key = \"file-key\"\n[mcp]\nread_only = true\n\
             confirm_destructive = \"off\"\nmax_response_bytes = 2048\n",
        )
        .unwrap();
        assert_eq!(
            config
                .core
                .api_key
                .as_ref()
                .map(ExposeSecret::expose_secret),
            Some("file-key")
        );
        assert!(config.mcp.read_only);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Off);
        assert_eq!(config.mcp.max_response_bytes, 2048);
    }

    #[test]
    fn confirm_destructive_reads_each_mode_from_the_file_and_the_environment() {
        for (spelling, mode) in [
            ("auto", ConfirmDestructive::Auto),
            ("require", ConfirmDestructive::Require),
            ("off", ConfirmDestructive::Off),
        ] {
            let file =
                load_text(&format!("[mcp]\nconfirm_destructive = \"{spelling}\"\n")).unwrap();
            assert_eq!(file.mcp.confirm_destructive, mode, "{spelling}");
            let env = MapEnv::new().with(ENV_MCP_CONFIRM_DESTRUCTIVE, spelling);
            let config = ServerConfig::load_with_env(empty_config(), &env).unwrap();
            assert_eq!(config.mcp.confirm_destructive, mode, "{spelling}");
        }
    }

    #[test]
    fn confirm_destructive_rejects_booleans() {
        for text in [
            "[mcp]\nconfirm_destructive = true\n",
            "[mcp]\nconfirm_destructive = false\n",
        ] {
            let error = load_text(text).unwrap_err();
            assert_matches!(error, Error::Config(ConfigError::Toml { .. }), "{text:?}");
        }
        for value in ["true", "false", "1", "0"] {
            let env = MapEnv::new().with(ENV_MCP_CONFIRM_DESTRUCTIVE, value);
            let error = ServerConfig::load_with_env(empty_config(), &env).unwrap_err();
            assert_eq!(
                invalid_env_var(&error),
                ENV_MCP_CONFIRM_DESTRUCTIVE,
                "{value}"
            );
        }
    }

    #[test]
    fn invalid_mcp_values_are_located_without_quoting_them() {
        for (text, column) in [
            ("[mcp]\nread_only = \"maybe\"\n", 13),
            ("[mcp]\nconfirm_destructive = \"maybe\"\n", 23),
            ("[mcp]\nmax_response_bytes = -1\n", 22),
        ] {
            let error = load_text(text).unwrap_err();
            let Error::Config(ConfigError::Toml {
                line,
                column: found,
                message,
                ..
            }) = error
            else {
                panic!("expected a TOML error for {text:?}, got {error:?}");
            };
            assert_eq!((line, found), (Some(2), Some(column)), "{text:?}");
            assert!(!message.contains("maybe"), "{message}");
        }
    }

    #[test]
    fn a_misspelled_setting_is_an_error_with_its_position() {
        let error = load_text("[mcp]\nread_onyl = true\n").unwrap_err();
        assert!(
            error.to_string().ends_with(
                " at line 2, column 1: unknown key, expected one of `read_only`, \
                 `confirm_destructive`, `max_response_bytes`"
            ),
            "{error}"
        );
    }

    #[test]
    fn an_empty_file_and_an_absent_mcp_section_preserve_defaults_and_env() {
        let dir = crate::test_support::TempDir::new();
        let written = dir.write("config.toml", "[log]\nlevel = \"warn\"\n");
        let empty = dir.write("empty.toml", "");
        for path in [&written, &empty] {
            let defaults = ServerConfig::load_with_env(at(path), &MapEnv::new()).unwrap();
            assert!(!defaults.mcp.read_only);
            assert_eq!(defaults.mcp.confirm_destructive, ConfirmDestructive::Auto);
            assert_eq!(defaults.mcp.max_response_bytes, DEFAULT_MAX_RESPONSE_BYTES);
            let env = MapEnv::new()
                .with(ENV_MCP_READ_ONLY, "true")
                .with(ENV_MCP_CONFIRM_DESTRUCTIVE, "require")
                .with(ENV_MCP_MAX_RESPONSE_BYTES, "2048");
            let configured = ServerConfig::load_with_env(at(path), &env).unwrap();
            assert!(configured.mcp.read_only);
            assert_eq!(
                configured.mcp.confirm_destructive,
                ConfirmDestructive::Require
            );
            assert_eq!(configured.mcp.max_response_bytes, 2048);
        }
    }

    #[test]
    fn the_example_file_loads_and_states_the_defaults() {
        let example = load_text(include_str!("../../../config.toml.example")).unwrap();
        let defaults = ServerConfig::default();
        assert_eq!(example.core.base_url, defaults.core.base_url);
        assert_eq!(example.core.http, defaults.core.http);
        assert_eq!(example.mcp.read_only, defaults.mcp.read_only);
        assert_eq!(
            example.mcp.max_response_bytes,
            defaults.mcp.max_response_bytes
        );
        assert_eq!(
            example.mcp.confirm_destructive,
            defaults.mcp.confirm_destructive
        );
    }

    #[test]
    fn an_empty_mcp_table_keeps_the_defaults() {
        let config = load_text("[mcp]\n").unwrap();
        assert!(!config.mcp.read_only);
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Auto);
        assert_eq!(config.mcp.max_response_bytes, 65536);
    }

    #[test]
    fn read_only_env_overrides_file_in_both_directions() {
        let dir = crate::test_support::TempDir::new();
        for file_value in [false, true] {
            let path = dir.write("config.toml", &format!("[mcp]\nread_only = {file_value}"));
            let env = MapEnv::new().with(ENV_MCP_READ_ONLY, (!file_value).to_string());
            let config = ServerConfig::load_with_env(at(&path), &env).unwrap();
            assert_eq!(config.mcp.read_only, !file_value, "file: {file_value}");
        }
    }

    #[test]
    fn read_only_env_accepts_boolean_spellings() {
        for (values, expected) in [
            (["1", "true", "yes", "on", " tRuE "], true),
            (["0", "false", "no", "off", " FaLsE "], false),
        ] {
            for value in values {
                let env = MapEnv::new().with(ENV_MCP_READ_ONLY, value);
                assert_eq!(
                    ServerConfig::load_with_env(empty_config(), &env)
                        .unwrap()
                        .mcp
                        .read_only,
                    expected,
                    "{value:?}"
                );
            }
        }
    }

    #[test]
    fn empty_or_unset_read_only_env_preserves_file() {
        let dir = crate::test_support::TempDir::new();
        let path = dir.write("config.toml", "[mcp]\nread_only = true");
        for env in [MapEnv::new(), MapEnv::new().with(ENV_MCP_READ_ONLY, "")] {
            assert!(
                ServerConfig::load_with_env(at(&path), &env)
                    .unwrap()
                    .mcp
                    .read_only
            );
        }
    }

    #[test]
    fn invalid_mcp_env_values_are_typed_errors_naming_the_variable() {
        for (variable, raw) in [
            (ENV_MCP_READ_ONLY, "maybe"),
            (ENV_MCP_CONFIRM_DESTRUCTIVE, "maybe"),
            (ENV_MCP_MAX_RESPONSE_BYTES, "lots"),
            (ENV_MCP_MAX_RESPONSE_BYTES, "-1"),
            (ENV_MCP_MAX_RESPONSE_BYTES, "18446744073709551616"),
        ] {
            let env = MapEnv::new().with(variable, raw);
            let error = ServerConfig::load_with_env(empty_config(), &env).unwrap_err();
            assert_eq!(invalid_env_var(&error), variable, "{raw}");
        }
    }

    #[test]
    fn empty_confirmation_and_budget_env_preserve_file_or_defaults() {
        let dir = crate::test_support::TempDir::new();
        let path = dir.write(
            "config.toml",
            "[mcp]\nconfirm_destructive = \"off\"\nmax_response_bytes = 2048",
        );
        let empty = dir.write("empty.toml", "");
        for env in [
            MapEnv::new(),
            MapEnv::new()
                .with(ENV_MCP_CONFIRM_DESTRUCTIVE, "")
                .with(ENV_MCP_MAX_RESPONSE_BYTES, ""),
        ] {
            let configured = ServerConfig::load_with_env(at(&path), &env).unwrap();
            assert_eq!(configured.mcp.confirm_destructive, ConfirmDestructive::Off);
            assert_eq!(configured.mcp.max_response_bytes, 2048);
            let defaults = ServerConfig::load_with_env(at(&empty), &env).unwrap();
            assert_eq!(defaults.mcp.confirm_destructive, ConfirmDestructive::Auto);
            assert_eq!(defaults.mcp.max_response_bytes, DEFAULT_MAX_RESPONSE_BYTES);
        }
    }

    #[test]
    fn max_response_bytes_env_override_applies() {
        let env = MapEnv::new().with("BAZARR_MCP_MAX_RESPONSE_BYTES", "4096");
        let config = ServerConfig::load_with_env(empty_config(), &env).unwrap();
        assert_eq!(config.mcp.max_response_bytes, 4096);
    }

    #[test]
    fn confirm_destructive_env_off_disables_confirmation() {
        let env = MapEnv::default().with("BAZARR_MCP_CONFIRM_DESTRUCTIVE", " Off ");
        let config = ServerConfig::load_with_env(empty_config(), &env)
            .expect("config loads with destructive confirmation disabled");
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Off);
    }
}
