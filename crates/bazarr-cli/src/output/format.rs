//! Value formatting helpers for the `bazarr` CLI.

use bazarr_core::models::{Paging, Subtitle, SubtitleLanguage};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use std::borrow::Cow;
use std::fmt::Display;

/// Formats a subtitle language as `code2` (falling back to `code3`, then the
/// display name, then `?`) with `:hi` and/or `:forced` suffixes appended.
fn lang_code_label(
    code2: Option<&str>,
    code3: Option<&str>,
    name: Option<&str>,
    hi: bool,
    forced: bool,
) -> String {
    let mut label = code2.or(code3).or(name).unwrap_or("?").to_string();
    if hi {
        label.push_str(":hi");
    }
    if forced {
        label.push_str(":forced");
    }
    label
}

/// Joins missing subtitle languages as a compact `code2`-with-suffix list
/// (e.g. `en, es:hi, fr:forced`); empty when nothing is missing.
pub(crate) fn missing_subtitles(langs: &[SubtitleLanguage]) -> String {
    langs
        .iter()
        .map(|l| {
            lang_code_label(
                l.code2.as_deref(),
                l.code3.as_deref(),
                l.name.as_deref(),
                l.hi == Some(true),
                l.forced == Some(true),
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Joins the subtitle languages already present on an item, same shape as
/// [`missing_subtitles`]; empty when there are none.
pub(crate) fn present_subtitles(subs: &[Subtitle]) -> String {
    subs.iter()
        .map(|s| {
            lang_code_label(
                s.code2.as_deref(),
                s.code3.as_deref(),
                s.name.as_deref(),
                s.hi == Some(true),
                s.forced == Some(true),
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Formats one subtitle language as a compact `code2`-with-suffix label
/// (e.g. `en`, `es:hi`, `fr:forced`), the same shape [`present_subtitles`] uses
/// per language; `?` when no code or name is present.
pub(crate) fn language_label(lang: &SubtitleLanguage) -> String {
    lang_code_label(
        lang.code2.as_deref(),
        lang.code3.as_deref(),
        lang.name.as_deref(),
        lang.hi == Some(true),
        lang.forced == Some(true),
    )
}

/// Prefers an absolute `parsed_timestamp`, falling back to the relative
/// `timestamp`; empty when both are absent. Shared by history and blacklist
/// rows, borrowing their non-ISO timestamp strings and returning the selected
/// value verbatim.
pub(crate) fn event_time(parsed: Option<&str>, relative: Option<&str>) -> String {
    parsed.or(relative).unwrap_or_default().to_string()
}

/// Formats a season/episode pair as `SxxEyy` (zero-padded to two digits);
/// empty unless both are known.
pub(crate) fn season_episode(season: Option<i32>, episode: Option<i32>) -> String {
    match (season, episode) {
        (Some(season), Some(episode)) => format!("S{season:02}E{episode:02}"),
        _ => String::new(),
    }
}

/// Formats a Unix-epoch instant as `YYYY-MM-DD HH:MM` and its UTC offset.
///
/// The time is in `zone`, the name Bazarr gives its own time zone, or in local
/// time when that names none; Bazarr sends a phrase such as `Undefined` when it
/// cannot tell.
///
/// Bazarr reports `start_time` as fractional epoch seconds (Python's
/// `time.time()`). Output is minute precision, so sub-second nanoseconds are
/// irrelevant and dropped. Returns an empty string when the value is not a
/// representable timestamp, so callers can omit the field via `push_field`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "epoch seconds are whole numbers within i64 range; an out-of-range f64 saturates to a value Timestamp::from_second rejects -> empty string"
)]
pub(crate) fn started_at(epoch_secs: f64, zone: Option<&str>) -> String {
    let secs = epoch_secs.trunc() as i64;
    let zone = zone
        .and_then(|name| TimeZone::get(name).ok())
        .unwrap_or_else(TimeZone::system);
    match Timestamp::from_second(secs) {
        Ok(started) => ZonedDateTime::new(started, zone)
            .strftime(STARTED_AT)
            .to_string(),
        Err(_out_of_range) => String::new(),
    }
}

/// How [`started_at`] writes an instant.
const STARTED_AT: &str = "%Y-%m-%d %H:%M %:z";

/// The table-mode label for a flag: `"Yes"` / `"No"`, or empty when Bazarr
/// did not send it.
pub(crate) fn bool_label(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "Yes",
        Some(false) => "No",
        None => "",
    }
}

/// Renders an optional value as a table or CSV cell, empty when absent.
pub(crate) fn cell<T: Display>(value: Option<&T>) -> String {
    value.map_or_default(ToString::to_string)
}

/// A one-line paging footer: `"Page {page} of {pages} ({total} records)"`,
/// where `paging` is the request and `total` the filtered set's row count.
///
/// A request with no page size is one page holding every record.
pub(crate) fn paging_footer(paging: Paging, total: u64) -> String {
    let (page, pages) = page_of(paging, total);
    format!("Page {page} of {pages} ({})", records(total))
}

/// Says why the page answering `paging` has no rows: it is past the end of
/// `total` rows, the filters match nothing, or, as `empty` words it, there is
/// nothing to list.
///
/// Without a `total`, any page after the first is past the end.
pub(crate) fn empty_page(
    empty: &'static str,
    paging: Paging,
    total: Option<u64>,
    filtered: bool,
) -> Cow<'static, str> {
    let (page, pages) = page_of(paging, total.unwrap_or_default());
    match total {
        Some(total) if total > 0 && page > pages => Cow::Owned(format!(
            "Page {page} is past the end; the last page is {pages} ({}).",
            records(total)
        )),
        None if page > 1 => Cow::Owned(format!("Page {page} is past the end.")),
        Some(_) | None if filtered => Cow::Borrowed("Nothing matches the filters."),
        Some(_) | None => Cow::Borrowed(empty),
    }
}

/// The one-based page `paging` asks for and how many pages `total` rows fill.
fn page_of(paging: Paging, total: u64) -> (u64, u64) {
    let size = paging.length().map_or(total, u64::from).max(1);
    let page = u64::from(paging.start())
        .checked_div(size)
        .unwrap_or_default()
        .saturating_add(1);
    (page, total.div_ceil(size).max(1))
}

/// Counts `total` records in words, such as `1 record`.
fn records(total: u64) -> String {
    let noun = if total == 1 { "record" } else { "records" };
    format!("{total} {noun}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When the sample Bazarr started: 2026-07-04 21:18:51.919 UTC.
    const STARTED: f64 = 1_783_199_931.919_142_7;

    #[test]
    fn started_at_uses_the_time_zone_of_bazarr() {
        for (zone, expected) in [
            ("UTC", "2026-07-04 21:18 +00:00"),
            ("America/Phoenix", "2026-07-04 14:18 -07:00"),
            ("Asia/Kolkata", "2026-07-05 02:48 +05:30"),
        ] {
            assert_eq!(started_at(STARTED, Some(zone)), expected, "{zone}");
        }
    }

    #[test]
    fn started_at_falls_back_to_local_time_without_a_known_zone() {
        for zone in [None, Some(""), Some("Undefined")] {
            let out = started_at(STARTED, zone);
            // The host's zone varies, so read the instant back.
            let parsed = jiff::fmt::strtime::parse(STARTED_AT, &out)
                .and_then(|time| time.to_timestamp())
                .unwrap_or_else(|error| panic!("{zone:?} gave {out:?}: {error}"));
            assert_eq!(parsed, "2026-07-04T21:18Z".parse().unwrap(), "{zone:?}");
        }
    }

    #[test]
    fn started_at_out_of_range_is_empty() {
        assert_eq!(started_at(f64::MAX, Some("UTC")), "");
    }

    #[test]
    fn missing_subtitles_joins_code2_with_suffixes() {
        let langs = vec![
            SubtitleLanguage {
                code2: Some("en".to_string()),
                ..Default::default()
            },
            SubtitleLanguage {
                code2: Some("es".to_string()),
                hi: Some(true),
                ..Default::default()
            },
            SubtitleLanguage {
                code2: Some("fr".to_string()),
                forced: Some(true),
                ..Default::default()
            },
        ];
        assert_eq!(missing_subtitles(&langs), "en, es:hi, fr:forced");
        assert_eq!(missing_subtitles(&[]), "");
    }

    #[test]
    fn lang_label_falls_back_when_code2_absent() {
        let langs = vec![SubtitleLanguage {
            code3: Some("dut".to_string()),
            ..Default::default()
        }];
        assert_eq!(missing_subtitles(&langs), "dut");
    }

    #[test]
    fn event_time_prefers_parsed_then_relative() {
        assert_eq!(event_time(Some("absolute"), Some("relative")), "absolute");
        assert_eq!(event_time(Some("absolute"), None), "absolute");
        assert_eq!(event_time(None, Some("relative")), "relative");
        assert_eq!(event_time(None, None), "");
        assert_eq!(event_time(Some(""), Some("relative")), "");
    }

    #[test]
    fn season_episode_zero_pads() {
        assert_eq!(season_episode(Some(1), Some(2)), "S01E02");
        assert_eq!(season_episode(Some(12), Some(134)), "S12E134");
        assert_eq!(season_episode(Some(1), None), "");
        assert_eq!(season_episode(None, Some(2)), "");
    }
}
