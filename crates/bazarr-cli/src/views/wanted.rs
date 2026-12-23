//! The views of `episodes wanted list` and `movies wanted list`: episodes
//! and movies missing subtitles.

use bazarr_catalog::ops::library::{self, ListWantedParams, WantedPage};
use bazarr_core::models::{Page, Paging, WantedEpisode, WantedMovie};

use super::View;
use crate::output::Outcome;
use crate::output::{self, ListView, format};

const EPISODE_HEADERS: [&str; 5] = ["Series", "Episode", "Title", "Missing", "Episode ID"];
const MOVIE_HEADERS: [&str; 3] = ["ID", "Title", "Missing"];

const EPISODE_VIEW: ListView<[WantedEpisode], 5> = ListView {
    headers: EPISODE_HEADERS,
    rows: episode_rows,
    empty: "No wanted episodes.",
};
const MOVIE_VIEW: ListView<[WantedMovie], 3> = ListView {
    headers: MOVIE_HEADERS,
    rows: movie_rows,
    empty: "No wanted movies.",
};

impl View for library::ListWanted {
    fn outcome(output: WantedPage, params: &ListWantedParams) -> Outcome {
        match output {
            WantedPage::Episode { page } => render_episodes(page, params.paging),
            WantedPage::Movie { page } => render_movies(page, params.paging),
        }
    }
}

fn render_episodes(page: Page<WantedEpisode>, paging: Paging) -> Outcome {
    let footer = output::page_footer(&page, paging);
    Outcome::list(&EPISODE_VIEW, page, |page| &page.data, footer)
}

fn render_movies(page: Page<WantedMovie>, paging: Paging) -> Outcome {
    let footer = output::page_footer(&page, paging);
    Outcome::list(&MOVIE_VIEW, page, |page| &page.data, footer)
}

fn episode_rows(items: &[WantedEpisode]) -> Vec<[String; 5]> {
    items
        .iter()
        .map(|e| {
            [
                output::cell(e.series_title.as_ref()),
                output::cell(e.episode_number.as_ref()),
                output::cell(e.episode_title.as_ref()),
                format::missing_subtitles(e.missing_subtitles.as_deref().unwrap_or_default()),
                e.sonarr_episode_id.to_string(),
            ]
        })
        .collect()
}

fn movie_rows(items: &[WantedMovie]) -> Vec<[String; 3]> {
    items
        .iter()
        .map(|m| {
            [
                m.radarr_id.to_string(),
                output::cell(m.title.as_ref()),
                format::missing_subtitles(m.missing_subtitles.as_deref().unwrap_or_default()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::SubtitleLanguage;

    use bazarr_core::models::{EpisodeId, MovieId};

    use super::*;
    use crate::test_support::bare;
    use serde_json::json;

    fn lang(code2: &str, hi: bool) -> SubtitleLanguage {
        SubtitleLanguage {
            code2: Some(code2.to_string()),
            hi: Some(hi),
            ..SubtitleLanguage::default()
        }
    }

    fn episodes() -> Vec<WantedEpisode> {
        vec![
            WantedEpisode {
                series_title: Some("Show".to_string()),
                episode_number: Some("1x02".to_string()),
                episode_title: Some("Pilot".to_string()),
                missing_subtitles: Some(vec![lang("en", false), lang("es", true)]),
                sonarr_episode_id: EpisodeId::new(7).unwrap(),
                ..bare::<WantedEpisode>(json!({ "sonarrEpisodeId": 1, "sonarrSeriesId": 1 }))
            },
            bare::<WantedEpisode>(json!({ "sonarrEpisodeId": 1, "sonarrSeriesId": 1 })),
        ]
    }

    fn movies() -> Vec<WantedMovie> {
        vec![
            WantedMovie {
                radarr_id: MovieId::new(3).unwrap(),
                title: Some("Film".to_string()),
                missing_subtitles: Some(vec![lang("fr", false)]),
                ..bare::<WantedMovie>(json!({ "radarrId": 1 }))
            },
            bare::<WantedMovie>(json!({ "radarrId": 1 })),
        ]
    }

    #[test]
    fn episode_rows_leave_absent_fields_empty() {
        assert_eq!(
            episode_rows(&episodes()),
            vec![
                ["Show", "1x02", "Pilot", "en, es:hi", "7"],
                ["", "", "", "", "1"],
            ]
        );
    }

    #[test]
    fn movie_rows_leave_absent_fields_empty() {
        assert_eq!(
            movie_rows(&movies()),
            vec![["3", "Film", "fr"], ["1", "", ""]]
        );
    }
}
