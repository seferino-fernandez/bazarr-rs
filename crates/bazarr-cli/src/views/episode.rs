//! The view of `episodes list`.

use bazarr_catalog::ops::library::{self, ListEpisodesParams};
use bazarr_core::models::{AsSent, Episode};

use super::View;
use crate::output::Outcome;
use crate::output::{self, ListView, format};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 6] = ["ID", "Episode", "Title", "Subs", "Missing", "Monitored"];

const VIEW: ListView<[AsSent<Episode>], 6> = ListView {
    headers: HEADERS,
    rows,
    empty: "No episodes found.",
};

impl View for library::ListEpisodes {
    fn outcome(output: Vec<AsSent<Episode>>, _params: &ListEpisodesParams) -> Outcome {
        Outcome::list(&VIEW, output, |items| items)
    }
}

fn rows(episodes: &[AsSent<Episode>]) -> Vec<[String; 6]> {
    episodes
        .iter()
        .map(|e| {
            [
                e.sonarr_episode_id.to_string(),
                format::season_episode(e.season, e.episode),
                output::cell(e.title.as_ref()),
                format::present_subtitles(e.subtitles.as_deref().unwrap_or_default()),
                format::missing_subtitles(e.missing_subtitles.as_deref().unwrap_or_default()),
                output::bool_label(e.monitored).to_string(),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{Subtitle, SubtitleLanguage};

    use bazarr_core::models::EpisodeId;

    use super::*;
    use crate::test_support::{bare, sent};
    use serde_json::json;

    fn episodes() -> Vec<AsSent<Episode>> {
        sent(&[
            Episode {
                sonarr_episode_id: EpisodeId::new(9).unwrap(),
                season: Some(1),
                episode: Some(2),
                title: Some("Pilot".to_string()),
                subtitles: Some(vec![Subtitle {
                    code2: Some("en".to_string()),
                    hi: Some(true),
                    ..Subtitle::default()
                }]),
                missing_subtitles: Some(vec![SubtitleLanguage {
                    code2: Some("es".to_string()),
                    ..SubtitleLanguage::default()
                }]),
                monitored: Some(true),
                ..bare::<Episode>(json!({ "sonarrEpisodeId": 1, "sonarrSeriesId": 1 }))
            },
            bare::<Episode>(json!({ "sonarrEpisodeId": 1, "sonarrSeriesId": 1 })),
        ])
    }

    #[test]
    fn rows_leave_absent_fields_empty() {
        assert_eq!(
            rows(&episodes()),
            vec![
                ["9", "S01E02", "Pilot", "en:hi", "es", "Yes"],
                ["1", "", "", "", "", ""],
            ]
        );
    }
}
