//! The views of `history stats`, `episodes history list` and `movies history
//! list`.

use bazarr_catalog::ops::history::{self, HistoryPage, HistoryStatsParams, ListHistoryParams};
use bazarr_core::models::{
    EpisodeHistoryEntry, HistoryAction, HistoryStats, MovieHistoryEntry, Page, Paging,
};

use super::View;
use crate::output::Outcome;
use crate::output::{self, ListView, format};

const EPISODE_HEADERS: [&str; 9] = [
    "Time",
    "Series",
    "Episode",
    "Action",
    "Language",
    "Provider",
    "Score",
    "Upgradable",
    "Blacklisted",
];
const MOVIE_HEADERS: [&str; 8] = [
    "Time",
    "Title",
    "Action",
    "Language",
    "Provider",
    "Score",
    "Upgradable",
    "Blacklisted",
];

const EPISODE_VIEW: ListView<[EpisodeHistoryEntry], 9> = ListView {
    headers: EPISODE_HEADERS,
    rows: episode_rows,
    empty: "No episode history.",
};
const MOVIE_VIEW: ListView<[MovieHistoryEntry], 8> = ListView {
    headers: MOVIE_HEADERS,
    rows: movie_rows,
    empty: "No movie history.",
};

impl View for history::GetHistoryStats {
    fn outcome(output: HistoryStats, _params: &HistoryStatsParams) -> Outcome {
        Outcome::HistoryStats(output)
    }
}

impl View for history::ListHistory {
    fn outcome(output: HistoryPage, params: &ListHistoryParams) -> Outcome {
        match output {
            HistoryPage::Episode { page } => render_episodes(page, params.paging),
            HistoryPage::Movie { page } => render_movies(page, params.paging),
        }
    }
}

fn render_episodes(page: Page<EpisodeHistoryEntry>, paging: Paging) -> Outcome {
    let footer = output::page_footer(&page, paging);
    Outcome::list(&EPISODE_VIEW, page, |page| &page.data, footer)
}

fn render_movies(page: Page<MovieHistoryEntry>, paging: Paging) -> Outcome {
    let footer = output::page_footer(&page, paging);
    Outcome::list(&MOVIE_VIEW, page, |page| &page.data, footer)
}

fn episode_rows(items: &[EpisodeHistoryEntry]) -> Vec<[String; 9]> {
    items
        .iter()
        .map(|e| {
            let episode = format!(
                "{} {}",
                output::cell(e.episode_number.as_ref()),
                output::cell(e.episode_title.as_ref())
            )
            .trim()
            .to_string();
            [
                format::event_time(e.parsed_timestamp.as_deref(), e.timestamp.as_deref()),
                output::cell(e.series_title.as_ref()),
                episode,
                e.action.map_or_default(HistoryAction::label).to_string(),
                e.language.as_ref().map_or_default(format::language_label),
                output::cell(e.provider.as_ref()),
                output::cell(e.score.as_ref()),
                output::bool_label(e.upgradable).to_string(),
                output::bool_label(e.blacklisted).to_string(),
            ]
        })
        .collect()
}

fn movie_rows(items: &[MovieHistoryEntry]) -> Vec<[String; 8]> {
    items
        .iter()
        .map(|m| {
            [
                format::event_time(m.parsed_timestamp.as_deref(), m.timestamp.as_deref()),
                output::cell(m.title.as_ref()),
                m.action.map_or_default(HistoryAction::label).to_string(),
                m.language.as_ref().map_or_default(format::language_label),
                output::cell(m.provider.as_ref()),
                output::cell(m.score.as_ref()),
                output::bool_label(m.upgradable).to_string(),
                output::bool_label(m.blacklisted).to_string(),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{HistoryAction, SubtitleLanguage};

    use super::*;
    use crate::test_support::bare;
    use serde_json::json;

    fn en() -> SubtitleLanguage {
        SubtitleLanguage {
            code2: Some("en".to_string()),
            ..SubtitleLanguage::default()
        }
    }

    fn episodes() -> Vec<EpisodeHistoryEntry> {
        vec![
            EpisodeHistoryEntry {
                action: Some(HistoryAction::Download),
                parsed_timestamp: Some("2026-10-19 10:00:00".to_string()),
                series_title: Some("Show".to_string()),
                episode_number: Some("1x02".to_string()),
                episode_title: Some("Pilot".to_string()),
                language: Some(en()),
                provider: Some("opensubtitles".to_string()),
                score: Some("95.0%".to_string()),
                upgradable: Some(true),
                ..bare::<EpisodeHistoryEntry>(json!({ "sonarrSeriesId": 1, "sonarrEpisodeId": 1 }))
            },
            EpisodeHistoryEntry {
                action: Some(HistoryAction::Delete),
                episode_number: Some("1x03".to_string()),
                blacklisted: Some(true),
                ..bare::<EpisodeHistoryEntry>(json!({ "sonarrSeriesId": 1, "sonarrEpisodeId": 1 }))
            },
        ]
    }

    fn movies() -> Vec<MovieHistoryEntry> {
        vec![
            MovieHistoryEntry {
                action: Some(HistoryAction::Download),
                timestamp: Some("2 days ago".to_string()),
                title: Some("Film".to_string()),
                language: Some(en()),
                provider: Some("podnapisi".to_string()),
                score: Some("88.0%".to_string()),
                blacklisted: Some(true),
                ..bare::<MovieHistoryEntry>(json!({ "radarrId": 1 }))
            },
            MovieHistoryEntry {
                action: Some(HistoryAction::Delete),
                ..bare::<MovieHistoryEntry>(json!({ "radarrId": 1 }))
            },
        ]
    }

    #[test]
    fn episode_rows_join_number_and_title_and_leave_absent_fields_empty() {
        assert_eq!(
            episode_rows(&episodes()),
            vec![
                [
                    "2026-10-19 10:00:00",
                    "Show",
                    "1x02 Pilot",
                    "Download",
                    "en",
                    "opensubtitles",
                    "95.0%",
                    "Yes",
                    "",
                ],
                ["", "", "1x03", "Delete", "", "", "", "", "Yes"],
            ]
        );
    }

    #[test]
    fn movie_rows_fall_back_to_relative_time_and_leave_absent_fields_empty() {
        assert_eq!(
            movie_rows(&movies()),
            vec![
                [
                    "2 days ago",
                    "Film",
                    "Download",
                    "en",
                    "podnapisi",
                    "88.0%",
                    "",
                    "Yes",
                ],
                ["", "", "Delete", "", "", "", "", ""],
            ]
        );
    }
}
