//! Chooses the tracing level from the verbosity flag and the configured level.

use tracing_subscriber::filter::LevelFilter;

/// Applies when neither `-v`/`-q` nor a configured `log.level` sets the level.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::ERROR;

/// Resolves the tracing level, returning any warning for the caller to print once.
///
/// An explicit verbosity flag wins over the configured value, then
/// [`DEFAULT_LOG_LEVEL`]. An invalid configured value falls back to the
/// default with a warning. `RUST_LOG` is applied separately by the caller.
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
                "bazarr: warning: ignoring invalid log level \"{value}\" \
                 (expected trace, debug, info, warn, error or off); using {DEFAULT_LOG_LEVEL}"
            )),
        ),
    }
}

/// The filter applied when `RUST_LOG` is unset: `level` for core, for the
/// catalogue (where dispatch runs) and for this crate.
pub(crate) fn default_filter(level: LevelFilter) -> String {
    format!("bazarr_core={level},bazarr_catalog={level},bazarr_cli={level}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_filter_covers_core_dispatch_and_the_cli_at_the_level() {
        assert_eq!(
            default_filter(LevelFilter::DEBUG),
            "bazarr_core=debug,bazarr_catalog=debug,bazarr_cli=debug"
        );
        assert_eq!(
            default_filter(LevelFilter::OFF),
            "bazarr_core=off,bazarr_catalog=off,bazarr_cli=off"
        );
    }

    #[test]
    fn unset_level_defaults_to_errors_only() {
        assert_eq!(resolve_log_level(None, None), (LevelFilter::ERROR, None));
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
            assert_eq!(resolve_log_level(None, Some(value)), (expected, None));
        }
    }

    #[test]
    fn the_flag_wins_over_any_configured_level_without_a_warning() {
        for configured in [None, Some("debug"), Some("loud")] {
            for flag in [LevelFilter::OFF, LevelFilter::WARN] {
                assert_eq!(resolve_log_level(Some(flag), configured), (flag, None));
            }
        }
    }

    #[test]
    fn an_invalid_configured_level_warns_and_defaults_to_errors_only() {
        assert_eq!(
            resolve_log_level(None, Some("loud")),
            (
                LevelFilter::ERROR,
                Some(
                    "bazarr: warning: ignoring invalid log level \"loud\" \
                     (expected trace, debug, info, warn, error or off); using error"
                        .to_owned()
                )
            )
        );
    }
}
