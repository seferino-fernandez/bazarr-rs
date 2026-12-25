use crate::Result;
use crate::base_url::BaseUrl;
use crate::config::toml_error;
use crate::config::{Config, HttpConfig, LogConfig};
use crate::env::{Env, SystemEnv, env_non_empty, env_non_empty_path};
use crate::error::{ConfigError, Error};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny, IntoDeserializer};
use std::io;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ENV_BASE_URL: &str = "BAZARR_BASE_URL";
const ENV_API_KEY: &str = "BAZARR_API_KEY";
const ENV_API_KEY_FILE: &str = "BAZARR_API_KEY_FILE";
const ENV_CONFIG: &str = "BAZARR_CONFIG";
const ENV_LOG_LEVEL: &str = "BAZARR_LOG_LEVEL";
const ENV_TIMEOUT: &str = "BAZARR_HTTP_TIMEOUT_SECS";
const ENV_TRANSFER_TIMEOUT: &str = "BAZARR_HTTP_TRANSFER_TIMEOUT_SECS";

/// Explicit settings that outrank every environment and file layer.
///
/// A command-line adapter fills these from its flags. Absent fields leave the
/// lower layers in charge.
///
/// # Examples
///
/// ```
/// use bazarr_core::{Config, ConfigOverrides, ExposeSecret, SecretString};
/// use bazarr_core::env::MapEnv;
///
/// let file = tempfile::NamedTempFile::new()?;
/// let env = MapEnv::new().with("BAZARR_API_KEY_FILE", "/nonexistent");
/// let overrides = ConfigOverrides {
///     config: Some(file.path().to_path_buf()),
///     base_url: Some("https://bazarr.example.test".into()),
///     api_key: Some(SecretString::from("cli-key")),
/// };
/// let config = Config::load_with_env(overrides, &env)?;
///
/// assert_eq!(config.base_url.as_str(), "https://bazarr.example.test/");
/// assert_eq!(config.api_key.as_ref().map(|key| key.expose_secret()), Some("cli-key"));
/// # Ok::<(), bazarr_core::Error>(())
/// ```
#[derive(Debug, Default, Clone)]
pub struct ConfigOverrides {
    /// Selects the configuration file instead of `BAZARR_CONFIG` or the default path.
    pub config: Option<PathBuf>,
    /// Replaces the Bazarr server URL from every lower layer.
    pub base_url: Option<String>,
    /// Replaces the API key from every lower layer; a blank value is an error.
    pub api_key: Option<SecretString>,
}

/// Names the keys of [`ConfigFile`].
const CORE_KEYS: [&str; 5] = ["base_url", "api_key", "api_key_file", "log", "http"];

/// Holds the core settings of `config.toml`. [`parse`] rejects unknown keys
/// first, because only it knows which tables belong to the caller.
#[derive(Default, Deserialize)]
struct ConfigFile {
    base_url: Option<String>,
    api_key: Option<SecretString>,
    api_key_file: Option<String>,
    #[serde(default)]
    log: LogFile,
    #[serde(default)]
    http: HttpFile,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LogFile {
    level: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct HttpFile {
    timeout_secs: Option<NonZeroU64>,
    transfer_timeout_secs: Option<NonZeroU64>,
}

impl Config {
    /// Loads configuration from `overrides`, the process environment and the
    /// configuration file.
    ///
    /// When no file is named and the default one does not exist, it is treated
    /// as empty, so defaults and the higher layers still produce a
    /// configuration. The `[mcp]` table of a file shared with `bazarr-mcp` is
    /// accepted and left unread; any other unknown key is an error.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the configuration file cannot be read
    /// or a named one does not exist ([`ConfigError::File`]), the file is not
    /// valid TOML or has an unknown key ([`ConfigError::Toml`]), a
    /// `BAZARR_*` variable is malformed
    /// ([`ConfigError::InvalidEnv`]), the winning API-key file cannot be read
    /// ([`ConfigError::SecretFile`]), the winning API key is blank
    /// ([`ConfigError::BlankApiKey`]), the winning base URL is invalid
    /// ([`ConfigError::InvalidBaseUrl`]), or both `api_key` and
    /// `api_key_file` are set in the file and no higher layer supplies the
    /// key ([`ConfigError::ConflictingApiKey`]).
    pub fn load(overrides: ConfigOverrides) -> Result<Self> {
        Self::load_with_env(overrides, &SystemEnv)
    }

    /// Loads configuration using an injected environment source.
    ///
    /// Follows the same precedence as [`load`](Self::load), but obtains every
    /// environment variable through `env`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::{Config, ConfigOverrides, ExposeSecret};
    /// use bazarr_core::env::MapEnv;
    ///
    /// let file = tempfile::NamedTempFile::new()?;
    /// let overrides = ConfigOverrides {
    ///     config: Some(file.path().to_path_buf()),
    ///     ..ConfigOverrides::default()
    /// };
    /// let env = MapEnv::new()
    ///     .with("BAZARR_BASE_URL", "https://bazarr.example.test")
    ///     .with("BAZARR_API_KEY", "example-key");
    /// let config = Config::load_with_env(overrides, &env)?;
    ///
    /// assert_eq!(config.base_url.as_str(), "https://bazarr.example.test/");
    /// assert_eq!(config.api_key.as_ref().map(|key| key.expose_secret()), Some("example-key"));
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`load`](Self::load).
    pub fn load_with_env(overrides: ConfigOverrides, env: &impl Env) -> Result<Self> {
        // `bazarr-mcp` keeps its settings in the same file and checks them itself.
        Self::load_with_extension::<IgnoredAny>(overrides, env, &["mcp"]).map(|(config, _)| config)
    }

    /// Loads configuration and the caller's own settings from one read of
    /// the configuration file.
    ///
    /// `tables` names the caller's top-level tables; any other key that is not
    /// core's is an error. `X` is deserialized from the whole document, so a
    /// type such as `struct Extension { #[serde(default)] mcp: McpConfig }`
    /// picks out its own table. When no file exists, `X` is
    /// [`Default::default`].
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::{Config, ConfigOverrides};
    /// use bazarr_core::env::MapEnv;
    ///
    /// #[derive(Default, serde::Deserialize)]
    /// struct Extension {
    ///     #[serde(default)]
    ///     tool: ToolTable,
    /// }
    /// #[derive(Default, serde::Deserialize)]
    /// struct ToolTable {
    ///     #[serde(default)]
    ///     limit: u32,
    /// }
    ///
    /// let file = tempfile::NamedTempFile::new()?;
    /// std::fs::write(file.path(), "base_url = \"http://h:6767\"\n[tool]\nlimit = 7\n")?;
    /// let overrides = ConfigOverrides {
    ///     config: Some(file.path().to_path_buf()),
    ///     ..ConfigOverrides::default()
    /// };
    /// let (config, extension) =
    ///     Config::load_with_extension::<Extension>(overrides, &MapEnv::new(), &["tool"])?;
    ///
    /// assert_eq!(config.base_url.as_str(), "http://h:6767/");
    /// assert_eq!(extension.tool.limit, 7);
    /// # Ok::<(), bazarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`load`](Self::load). A value that does not
    /// fit `X` is a [`ConfigError::Toml`] with its position.
    pub fn load_with_extension<X>(
        overrides: ConfigOverrides,
        env: &impl Env,
        tables: &[&str],
    ) -> Result<(Self, X)>
    where
        X: DeserializeOwned + Default,
    {
        let (file, extension) = match read_config_file(overrides.config.as_deref(), env)? {
            Some((path, text)) => parse(&path, &text, tables)?,
            None => (ConfigFile::default(), X::default()),
        };
        Ok((resolve(file, overrides, env)?, extension))
    }

    /// Resolves the configuration path according to the documented precedence.
    ///
    /// An explicit path wins over `BAZARR_CONFIG`, which wins over
    /// [`default_config_path`] for this platform's directories.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    /// use bazarr_core::Config;
    /// use bazarr_core::env::MapEnv;
    ///
    /// let env = MapEnv::new().with("BAZARR_CONFIG", "/tmp/bazarr.toml");
    /// assert_eq!(
    ///     Config::resolve_config_path(None, &env),
    ///     Some(PathBuf::from("/tmp/bazarr.toml")),
    /// );
    /// assert_eq!(
    ///     Config::resolve_config_path(Some(Path::new("local.toml")), &env),
    ///     Some(PathBuf::from("local.toml")),
    /// );
    /// ```
    pub fn resolve_config_path(path: Option<&Path>, env: &impl Env) -> Option<PathBuf> {
        named_config_path(path, env).or_else(platform_config_path)
    }
}

/// Returns the path that `--config` or `BAZARR_CONFIG` names.
fn named_config_path(path: Option<&Path>, env: &impl Env) -> Option<PathBuf> {
    path.map(Path::to_path_buf)
        .or_else(|| env_non_empty_path(env, ENV_CONFIG))
}

/// Returns [`default_config_path`] for this platform's directories.
fn platform_config_path() -> Option<PathBuf> {
    default_config_path(dirs::config_dir().as_deref(), dirs::home_dir().as_deref())
}

/// Reads the configuration file and returns its path and text, or `None` when
/// no file is named and the default one does not exist.
fn read_config_file(flag: Option<&Path>, env: &impl Env) -> Result<Option<(PathBuf, String)>> {
    let named = named_config_path(flag, env);
    let may_be_missing = named.is_none();
    let Some(path) = named.or_else(platform_config_path) else {
        return Ok(None);
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some((path, text))),
        Err(error) if may_be_missing && is_missing(&error) => Ok(None),
        Err(error) => Err(Error::Config(ConfigError::File {
            path,
            kind: error.kind(),
        })),
    }
}

/// Reports whether `error` says the file does not exist, rather than that it
/// could not be reached.
fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Chooses the default configuration file from the platform configuration
/// and home directories.
///
/// Returns `config_dir/bazarr/config.toml` when that file exists or cannot be
/// checked, and otherwise `home_dir/.config/bazarr/config.toml` whether or not
/// it exists.
/// Returns `None` only when neither directory is known.
///
/// # Examples
///
/// ```
/// use bazarr_core::config::default_config_path;
/// use std::path::{Path, PathBuf};
///
/// assert_eq!(
///     default_config_path(Some(Path::new("/nonexistent")), Some(Path::new("/home/me"))),
///     Some(PathBuf::from("/home/me/.config/bazarr/config.toml")),
/// );
/// assert_eq!(default_config_path(None, None), None);
/// ```
pub fn default_config_path(config_dir: Option<&Path>, home_dir: Option<&Path>) -> Option<PathBuf> {
    match config_dir.map(|dir| dir.join("bazarr").join("config.toml")) {
        Some(platform) if !platform.metadata().is_err_and(|e| is_missing(&e)) => Some(platform),
        _ => home_dir.map(|dir| dir.join(".config").join("bazarr").join("config.toml")),
    }
}

/// Parses `text` once and deserializes both core's settings and `X` from it,
/// so each error keeps its line and column. A top-level key that is neither
/// core's nor one of `tables` is an error.
fn parse<X: DeserializeOwned>(path: &Path, text: &str, tables: &[&str]) -> Result<(ConfigFile, X)> {
    let error = |e: &toml::de::Error| Error::Config(toml_error::describe(path, text, e));
    let document = toml::de::DeTable::parse(text).map_err(|e| error(&e))?;
    let known: Vec<&str> = CORE_KEYS.iter().chain(tables).copied().collect();
    let unknown = document
        .get_ref()
        .keys()
        .filter(|key| !known.contains(&key.get_ref().as_ref()))
        .map(toml::Spanned::span)
        .min_by_key(|span| span.start);
    if unknown.is_some() {
        let expected = format!("one of `{}`", known.join("`, `"));
        return Err(Error::Config(toml_error::unknown_key(
            path, text, unknown, &expected,
        )));
    }
    let file =
        ConfigFile::deserialize(document.clone().into_deserializer()).map_err(|e| error(&e))?;
    let extension = X::deserialize(document.into_deserializer()).map_err(|e| error(&e))?;
    Ok((file, extension))
}

/// Layers `overrides` and the environment over the file's settings.
fn resolve(file: ConfigFile, overrides: ConfigOverrides, env: &impl Env) -> Result<Config> {
    let base_url = match overrides.base_url {
        Some(url) => Some(url),
        None => env_non_empty(env, ENV_BASE_URL)
            .map_err(Error::Config)?
            .or(file.base_url),
    }
    .map(|url| BaseUrl::parse(&url).map_err(Error::Config))
    .transpose()?
    .unwrap_or_default();
    let api_key = resolve_api_key(overrides.api_key, file.api_key, file.api_key_file, env)?;
    let defaults = HttpConfig::default();
    Ok(Config {
        base_url,
        api_key,
        log: LogConfig {
            // Adapters ignore an unknown level with a warning, so one that is
            // not valid Unicode is passed on instead of being an error here.
            level: env
                .get(ENV_LOG_LEVEL)
                .filter(|level| !level.is_empty())
                .map(|level| level.to_string_lossy().into_owned())
                .or(file.log.level),
        },
        http: HttpConfig {
            timeout: seconds(env, ENV_TIMEOUT, file.http.timeout_secs)?.unwrap_or(defaults.timeout),
            transfer_timeout: seconds(env, ENV_TRANSFER_TIMEOUT, file.http.transfer_timeout_secs)?
                .unwrap_or(defaults.transfer_timeout),
        },
    })
}

/// Returns the duration from `var`, or else from the file. Zero is an error in
/// both, because every request would fail at once.
fn seconds(
    env: &impl Env,
    var: &'static str,
    file: Option<NonZeroU64>,
) -> Result<Option<Duration>> {
    let from_env = env_non_empty(env, var)
        .map_err(Error::Config)?
        .map(|value| {
            value.parse().map_err(|_parse_error| {
                Error::Config(ConfigError::InvalidEnv {
                    var,
                    expected: "a whole number of seconds, at least 1",
                })
            })
        })
        .transpose()?;
    Ok(from_env
        .or(file)
        .map(|seconds: NonZeroU64| Duration::from_secs(seconds.get())))
}

/// Resolves the API key from the highest layer that supplies one.
///
/// The order is the override, `BAZARR_API_KEY`, `BAZARR_API_KEY_FILE`, then
/// `api_key` or `api_key_file`. Lower layers are never read, so a blank
/// winning key is an error rather than a fall-through.
fn resolve_api_key(
    override_value: Option<SecretString>,
    file_value: Option<SecretString>,
    file_path: Option<String>,
    env: &impl Env,
) -> Result<Option<SecretString>> {
    let (key, layer) = if let Some(v) = override_value {
        (v, "--api-key".to_string())
    } else if let Some(v) = env_non_empty(env, ENV_API_KEY).map_err(Error::Config)? {
        (SecretString::from(v), ENV_API_KEY.to_string())
    } else if let Some(p) = env_non_empty_path(env, ENV_API_KEY_FILE) {
        (
            read_secret_file(ENV_API_KEY_FILE, &p)?,
            format!("{ENV_API_KEY_FILE} ({})", p.display()),
        )
    } else {
        match (file_value, file_path) {
            (Some(_), Some(_)) => {
                return Err(Error::Config(ConfigError::ConflictingApiKey));
            }
            (Some(v), None) => (v, "api_key in config.toml".to_string()),
            (None, Some(p)) => (
                read_secret_file("api_key_file", Path::new(&p))?,
                "api_key_file in config.toml".to_string(),
            ),
            (None, None) => return Ok(None),
        }
    };
    if key.expose_secret().trim().is_empty() {
        return Err(Error::Config(ConfigError::BlankApiKey { source: layer }));
    }
    Ok(Some(key))
}

/// Reads a secret from the file that the `source` setting names and removes
/// surrounding whitespace.
fn read_secret_file(source: &'static str, path: &Path) -> Result<SecretString> {
    let raw = std::fs::read_to_string(path)
        .map(SecretString::from)
        .map_err(|error| {
            Error::Config(ConfigError::SecretFile {
                source,
                path: path.to_path_buf(),
                kind: error.kind(),
            })
        })?;
    Ok(SecretString::from(raw.expose_secret().trim()))
}
