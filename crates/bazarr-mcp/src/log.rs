//! Chooses what is logged from `RUST_LOG`, the verbosity flag and the
//! configured level.

use std::ffi::OsStr;

use tracing::level_filters::LevelFilter;
use tracing_subscriber::EnvFilter;

/// Applies when neither `-v`/`-q` nor a configured `log.level` sets the level.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::INFO;

/// Resolves the tracing level, returning any warning for the caller to print once.
///
/// An explicit verbosity flag wins over the configured value, then
/// [`DEFAULT_LOG_LEVEL`]. An invalid configured value falls back to the
/// default with a warning.
pub(crate) fn resolve_log_level(
    flag: Option<LevelFilter>,
    configured: Option<&str>,
) -> (LevelFilter, Option<String>) {
    if let Some(level) = flag {
        return (level, None);
    }
    let Some(value) = configured else {
        return (DEFAULT_LOG_LEVEL, None);
    };
    match value.parse() {
        Ok(level) => (level, None),
        Err(_) => (
            DEFAULT_LOG_LEVEL,
            Some(format!(
                "warning: ignoring invalid log level \"{value}\" \
                 (expected trace, debug, info, warn, error or off); using {DEFAULT_LOG_LEVEL}"
            )),
        ),
    }
}

/// Parses `RUST_LOG`, where a word on its own must be a level.
///
/// [`EnvFilter`] takes any other word for a target, so a misspelled level would
/// silence every log without a warning.
fn parse_filter(value: &str) -> Option<EnvFilter> {
    let known = |part: &str| part.contains(['=', '[']) || part.parse::<LevelFilter>().is_ok();
    if value.split(',').all(known) {
        EnvFilter::try_new(value).ok()
    } else {
        None
    }
}

/// Builds the filter `rust_log` asks for, returning any warning for the caller
/// to print once.
///
/// `level` applies instead when `rust_log` is unset, empty or invalid.
pub(crate) fn resolve_filter(
    rust_log: Option<&OsStr>,
    level: LevelFilter,
) -> (EnvFilter, Option<String>) {
    let default = || {
        EnvFilter::new(format!(
            "bazarr_core={level},bazarr_mcp={level},rmcp={level}"
        ))
    };
    let Some(value) = rust_log.filter(|value| !value.is_empty()) else {
        return (default(), None);
    };
    match value.to_str().and_then(parse_filter) {
        Some(filter) => (filter, None),
        None => (
            default(),
            Some(format!(
                "warning: ignoring invalid RUST_LOG \"{}\" \
                 (expected directives such as debug or bazarr_core=debug); using {level}",
                value.display()
            )),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_log_takes_levels_and_directives_but_no_other_word() {
        let warns = |value: &str| {
            let (_filter, warning) = resolve_filter(Some(value.as_ref()), LevelFilter::INFO);
            warning.is_some()
        };
        for valid in [
            "debug",
            "WARN",
            "3",
            "info,bazarr_core=trace",
            "[send]",
            "off,",
        ] {
            assert!(!warns(valid), "{valid}");
        }
        for invalid in ["loud", "bazarr_core", "info,bazarr_core", "info, debug"] {
            assert!(warns(invalid), "{invalid}");
        }
    }

    #[test]
    fn unset_level_defaults_to_info() {
        assert_eq!(resolve_log_level(None, None), (LevelFilter::INFO, None));
    }

    #[test]
    fn configured_levels_apply_without_a_flag() {
        for (value, expected) in [
            ("trace", LevelFilter::TRACE),
            ("debug", LevelFilter::DEBUG),
            ("info", LevelFilter::INFO),
            ("warn", LevelFilter::WARN),
            ("error", LevelFilter::ERROR),
            ("off", LevelFilter::OFF),
        ] {
            assert_eq!(
                resolve_log_level(None, Some(value)),
                (expected, None),
                "{value}"
            );
        }
    }

    #[test]
    fn the_flag_wins_over_any_configured_level_without_a_warning() {
        for configured in [None, Some("debug"), Some("loud")] {
            for flag in [LevelFilter::OFF, LevelFilter::WARN] {
                assert_eq!(
                    resolve_log_level(Some(flag), configured),
                    (flag, None),
                    "{flag}, {configured:?}"
                );
            }
        }
    }

    #[test]
    fn an_invalid_configured_level_warns_and_defaults_to_info() {
        assert_eq!(
            resolve_log_level(None, Some("loud")),
            (
                LevelFilter::INFO,
                Some(
                    "warning: ignoring invalid log level \"loud\" \
                     (expected trace, debug, info, warn, error or off); using info"
                        .to_owned()
                )
            )
        );
    }
}
