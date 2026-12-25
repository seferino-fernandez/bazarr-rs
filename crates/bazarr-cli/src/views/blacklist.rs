//! The views of `episodes blacklist` and `movies blacklist`.

use bazarr_catalog::Operation;
use bazarr_catalog::ops::blacklist::{
    self, AddBlacklistParams, BlacklistItems, DeleteBlacklistParams, ListBlacklistParams,
};
use bazarr_core::models::{
    AsSent, BlacklistSelector, EpisodeBlacklistEntry, MediaKind, MovieBlacklistEntry,
    ProviderSubtitle, SubtitleLanguage,
};

use super::subtitles::target_label;
use super::{View, receipt_views};
use crate::output::Outcome;
use crate::output::{self, ListView, format};

const EPISODE_HEADERS: [&str; 6] = [
    "Time", "Series", "Episode", "Provider", "Language", "Subs Id",
];
const MOVIE_HEADERS: [&str; 5] = ["Time", "Title", "Provider", "Language", "Subs Id"];

const EPISODE_VIEW: ListView<[AsSent<EpisodeBlacklistEntry>], 6> = ListView {
    headers: EPISODE_HEADERS,
    rows: episode_rows,
    empty: "No blacklisted episode subtitles.",
};
const MOVIE_VIEW: ListView<[AsSent<MovieBlacklistEntry>], 5> = ListView {
    headers: MOVIE_HEADERS,
    rows: movie_rows,
    empty: "No blacklisted movie subtitles.",
};

impl View for blacklist::ListBlacklist {
    fn outcome(output: BlacklistItems, params: &ListBlacklistParams) -> Outcome {
        let paging = params.paging;
        match output {
            BlacklistItems::Episode(items) => {
                Outcome::part_of_list(&EPISODE_VIEW, items, |items| items, paging, false)
            }
            BlacklistItems::Movie(items) => {
                Outcome::part_of_list(&MOVIE_VIEW, items, |items| items, paging, false)
            }
        }
    }
}

receipt_views!(
    blacklist::AddBlacklist => |params: &AddBlacklistParams| {
        format!(
            "blacklist and delete subtitles {} of {}",
            params.subtitles_path,
            target_label(params.media_type, params.id, params.series_id)
        )
    },
    blacklist::DeleteBlacklist => |params: &DeleteBlacklistParams| {
        BlacklistSelector::from_parts(params.all, params.provider.clone(), params.subs_id.clone())
            .map_or_else(
                |_invalid| blacklist::DeleteBlacklist::SPEC.about.to_owned(),
                |selector| delete_operation(params.media_type, &selector),
            )
    },
);

/// Names a blacklist `delete` for the confirmation prompt.
fn delete_operation(kind: MediaKind, selector: &BlacklistSelector) -> String {
    match selector {
        BlacklistSelector::All => format!("delete the entire {kind} blacklist"),
        BlacklistSelector::Entry(ProviderSubtitle { provider, subs_id }) => {
            format!("delete the {kind} blacklist entry {subs_id} from {provider}")
        }
    }
}

fn language_cell(language: Option<&SubtitleLanguage>) -> String {
    language.map_or_default(format::language_label)
}

fn episode_rows(entries: &[AsSent<EpisodeBlacklistEntry>]) -> Vec<[String; 6]> {
    entries
        .iter()
        .map(|e| {
            [
                format::event_time(e.parsed_timestamp.as_deref(), e.timestamp.as_deref()),
                output::cell(e.series_title.as_ref()),
                output::cell(e.episode_number.as_ref()),
                output::cell(e.provider.as_ref()),
                language_cell(e.language.as_ref()),
                output::cell(e.subs_id.as_ref()),
            ]
        })
        .collect()
}

fn movie_rows(entries: &[AsSent<MovieBlacklistEntry>]) -> Vec<[String; 5]> {
    entries
        .iter()
        .map(|m| {
            [
                format::event_time(m.parsed_timestamp.as_deref(), m.timestamp.as_deref()),
                output::cell(m.title.as_ref()),
                output::cell(m.provider.as_ref()),
                language_cell(m.language.as_ref()),
                output::cell(m.subs_id.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::{bare, sent};
    use serde_json::json;

    fn forced_en() -> SubtitleLanguage {
        SubtitleLanguage {
            code2: Some("en".to_string()),
            forced: Some(true),
            ..SubtitleLanguage::default()
        }
    }

    fn episodes() -> Vec<AsSent<EpisodeBlacklistEntry>> {
        sent(&[
            EpisodeBlacklistEntry {
                parsed_timestamp: Some("2026-10-19 10:00:00".to_string()),
                timestamp: Some("1 hour ago".to_string()),
                series_title: Some("Show".to_string()),
                episode_number: Some("1x02".to_string()),
                provider: Some("opensubtitles".to_string()),
                language: Some(forced_en()),
                subs_id: Some("abc".to_string()),
                ..bare::<EpisodeBlacklistEntry>(json!({ "sonarrSeriesId": 1 }))
            },
            EpisodeBlacklistEntry {
                timestamp: Some("1 hour ago".to_string()),
                ..bare::<EpisodeBlacklistEntry>(json!({ "sonarrSeriesId": 1 }))
            },
        ])
    }

    fn movies() -> Vec<AsSent<MovieBlacklistEntry>> {
        sent(&[
            MovieBlacklistEntry {
                parsed_timestamp: Some("2026-10-19 10:00:00".to_string()),
                title: Some("Film".to_string()),
                provider: Some("podnapisi".to_string()),
                language: Some(forced_en()),
                subs_id: Some("xyz".to_string()),
                ..bare::<MovieBlacklistEntry>(json!({ "radarrId": 1 }))
            },
            bare::<MovieBlacklistEntry>(json!({ "radarrId": 1 })),
        ])
    }

    #[test]
    fn episode_rows_prefer_parsed_time_and_leave_absent_fields_empty() {
        assert_eq!(
            episode_rows(&episodes()),
            vec![
                [
                    "2026-10-19 10:00:00",
                    "Show",
                    "1x02",
                    "opensubtitles",
                    "en:forced",
                    "abc",
                ],
                ["1 hour ago", "", "", "", "", ""],
            ]
        );
    }

    #[test]
    fn movie_rows_leave_absent_fields_empty() {
        assert_eq!(
            movie_rows(&movies()),
            vec![
                [
                    "2026-10-19 10:00:00",
                    "Film",
                    "podnapisi",
                    "en:forced",
                    "xyz"
                ],
                ["", "", "", "", ""],
            ]
        );
    }
}
