//! Environment-variable sources used by the configuration loader.
//!
//! [`SystemEnv`] reads the process environment, while [`MapEnv`] provides a
//! deterministic in-memory source. [`env_non_empty`], [`env_non_empty_path`],
//! [`env_non_empty_u64`], and [`env_non_empty_bool`] treat a variable as
//! [`Config`](crate::Config) does: an unset or empty value leaves the lower
//! layer in charge, while a set but malformed value is a
//! [`ConfigError::InvalidEnv`]. The timeouts of `Config` also refuse zero,
//! which [`env_non_empty_u64`] accepts.

use crate::error::ConfigError;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

/// Describes the values [`env_non_empty`] accepts.
const EXPECTED_UNICODE: &str = "valid Unicode";
/// Describes the values [`env_non_empty_u64`] accepts.
const EXPECTED_U64: &str = "a non-negative whole number";
/// Describes the values [`env_non_empty_bool`] accepts.
const EXPECTED_BOOL: &str = "true/false, yes/no, on/off or 1/0";

/// Supplies environment-variable values to configuration loading.
///
/// [`SystemEnv`] reads the process environment. [`MapEnv`] stores values in an
/// in-memory map, which is useful when callers need deterministic inputs.
pub trait Env {
    /// Returns the raw value for a key, or `None` when it is unset.
    ///
    /// Mirrors [`std::env::var_os`]: empty strings round-trip as `Some("")`.
    /// Call sites that want to treat empty as missing should layer
    /// [`env_non_empty`] on top.
    fn get(&self, key: &str) -> Option<OsString>;
}

/// Reads [`Env`] values from the current process environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnv;

impl Env for SystemEnv {
    fn get(&self, key: &str) -> Option<OsString> {
        std::env::var_os(key)
    }
}

/// Stores [`Env`] values in memory without reading process state.
///
/// Missing keys return `None`, while inserted empty strings return `Some("")`
/// to match [`SystemEnv`].
///
/// # Examples
///
/// ```
/// use bazarr_core::env::{Env, MapEnv};
///
/// let env = MapEnv::new().with("BAZARR_LOG_LEVEL", "debug");
/// assert_eq!(env.get("BAZARR_LOG_LEVEL"), Some("debug".into()));
/// assert_eq!(env.get("MISSING"), None);
/// ```
#[derive(Debug, Default, Clone)]
pub struct MapEnv {
    vars: HashMap<String, OsString>,
}

impl MapEnv {
    /// Creates an empty environment source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a key-value pair and returns the updated source.
    #[must_use]
    pub fn with<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<String>,
        V: Into<OsString>,
    {
        self.vars.insert(key.into(), value.into());
        self
    }
}

impl Env for MapEnv {
    fn get(&self, key: &str) -> Option<OsString> {
        self.vars.get(key).cloned()
    }
}

/// Returns the value of `key` from `env` if it is set and non-empty.
///
/// Treats empty strings as "unset" so a `FOO=` line in a `.env` file or a
/// cleared-but-not-unset shell variable does not clobber a value coming from
/// TOML or defaults.
///
/// # Examples
///
/// ```
/// use bazarr_core::env::{MapEnv, env_non_empty};
///
/// let env = MapEnv::new().with("SET", "value").with("EMPTY", "");
/// assert_eq!(env_non_empty(&env, "SET")?.as_deref(), Some("value"));
/// assert_eq!(env_non_empty(&env, "EMPTY")?, None);
/// # Ok::<(), bazarr_core::error::ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is not
/// valid Unicode. The error never holds the value.
pub fn env_non_empty(env: &impl Env, key: &'static str) -> Result<Option<String>, ConfigError> {
    env.get(key)
        .filter(|value| !value.is_empty())
        .map(|value| {
            value
                .into_string()
                .map_err(|_value| invalid(key, EXPECTED_UNICODE))
        })
        .transpose()
}

/// Returns the path in `key` from `env` if it is set and non-empty.
///
/// Unlike [`env_non_empty`] it cannot fail, because a path need not be valid
/// Unicode.
///
/// # Examples
///
/// ```
/// use bazarr_core::env::{MapEnv, env_non_empty_path};
///
/// let env = MapEnv::new().with("SET", "/run/key").with("EMPTY", "");
/// assert_eq!(env_non_empty_path(&env, "SET"), Some("/run/key".into()));
/// assert_eq!(env_non_empty_path(&env, "EMPTY"), None);
/// ```
pub fn env_non_empty_path(env: &impl Env, key: &str) -> Option<PathBuf> {
    env.get(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Returns the value of `key` from `env` parsed as `u64`, if set.
///
/// Builds on [`env_non_empty`]: an unset or empty value is `Ok(None)`, leaving
/// the caller's current value untouched.
///
/// # Examples
///
/// ```
/// use bazarr_core::error::ConfigError;
/// use bazarr_core::env::{MapEnv, env_non_empty_u64};
///
/// let env = MapEnv::new().with("TIMEOUT", "45").with("INVALID", "fast");
/// assert_eq!(env_non_empty_u64(&env, "TIMEOUT")?, Some(45));
/// assert_eq!(env_non_empty_u64(&env, "UNSET")?, None);
/// assert!(matches!(
///     env_non_empty_u64(&env, "INVALID"),
///     Err(ConfigError::InvalidEnv { var: "INVALID", .. })
/// ));
/// # Ok::<(), ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is set and
/// not a `u64`. The error never holds the value.
pub fn env_non_empty_u64(env: &impl Env, key: &'static str) -> Result<Option<u64>, ConfigError> {
    env_non_empty(env, key)?
        .map(|value| {
            value
                .parse()
                .map_err(|_parse_error| invalid(key, EXPECTED_U64))
        })
        .transpose()
}

/// Returns the value of `key` from `env` parsed as a boolean, if set.
///
/// Accepts `1`/`true`/`yes`/`on` (case-insensitive, trimmed) as `true` and
/// `0`/`false`/`no`/`off` as `false`. An unset or empty value is `Ok(None)`,
/// leaving the caller's current value untouched.
///
/// # Examples
///
/// ```
/// use bazarr_core::error::ConfigError;
/// use bazarr_core::env::{MapEnv, env_non_empty_bool};
///
/// let env = MapEnv::new().with("ENABLED", "YES").with("DISABLED", "off");
/// assert_eq!(env_non_empty_bool(&env, "ENABLED")?, Some(true));
/// assert_eq!(env_non_empty_bool(&env, "DISABLED")?, Some(false));
/// # Ok::<(), ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is set and
/// not one of the accepted spellings. The error never holds the value.
pub fn env_non_empty_bool(env: &impl Env, key: &'static str) -> Result<Option<bool>, ConfigError> {
    let Some(value) = env_non_empty(env, key)? else {
        return Ok(None);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(Some(true)),
        "0" | "false" | "no" | "off" => Ok(Some(false)),
        _ => Err(invalid(key, EXPECTED_BOOL)),
    }
}

/// Builds the error for a set but malformed variable.
const fn invalid(var: &'static str, expected: &'static str) -> ConfigError {
    ConfigError::InvalidEnv { var, expected }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::assert_matches;

    #[test]
    fn bool_recognizes_false_spellings() {
        let env = MapEnv::new().with("FLAG", "off");
        assert_eq!(env_non_empty_bool(&env, "FLAG"), Ok(Some(false)));
    }

    #[test]
    fn bool_rejects_an_unrecognized_value_without_keeping_it() {
        let env = MapEnv::new().with("FLAG", "maybe");
        let error = env_non_empty_bool(&env, "FLAG").unwrap_err();
        assert_eq!(
            error,
            ConfigError::InvalidEnv {
                var: "FLAG",
                expected: EXPECTED_BOOL
            }
        );
        assert!(!format!("{error} {error:?}").contains("maybe"));
    }

    #[test]
    fn bool_unset_or_empty_key_is_none() {
        for env in [MapEnv::new(), MapEnv::new().with("FLAG", "")] {
            assert_eq!(env_non_empty_bool(&env, "FLAG"), Ok(None), "{env:?}");
        }
    }

    #[test]
    fn u64_rejects_a_non_number_without_keeping_it() {
        let env = MapEnv::new().with("N", "-1");
        let error = env_non_empty_u64(&env, "N").unwrap_err();
        assert_matches!(error, ConfigError::InvalidEnv { var: "N", .. });
        assert!(!format!("{error} {error:?}").contains("-1"));
    }
}
