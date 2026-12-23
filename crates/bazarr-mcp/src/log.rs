//! Chooses the tracing level from the verbosity flag and the configured level.

use tracing::level_filters::LevelFilter;

/// Applies when neither `-v`/`-q` nor a configured `log.level` sets the level.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::INFO;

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
                "warning: ignoring invalid log level \"{value}\" \
                 (expected trace, debug, info, warn, error or off); using {DEFAULT_LOG_LEVEL}"
            )),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
