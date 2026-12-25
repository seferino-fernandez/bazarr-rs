//! How movies render: the tables of `movies list` and `movies tags list`.

use bazarr_core::models::{AsSent, Movie, Page, Paging, Tag};

use crate::output::Outcome;
use crate::output::{self, ListView, format};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 7] = [
    "ID",
    "Title",
    "Year",
    "Subs",
    "Missing",
    "Profile",
    "Monitored",
];

const VIEW: ListView<[AsSent<Movie>], 7> = ListView {
    headers: HEADERS,
    rows,
    empty: "No movies in the library.",
};

/// Column header for `movies tags list`, shared by table and CSV output.
const TAG_HEADERS: [&str; 1] = ["Tag"];

pub(super) const TAGS_VIEW: ListView<[AsSent<Tag>], 1> = ListView {
    headers: TAG_HEADERS,
    rows: tag_rows,
    empty: "No movie tags.",
};

pub(super) fn render(page: Page<AsSent<Movie>>, paging: Paging, filtered: bool) -> Outcome {
    // `total` counts the filtered rows on Bazarr 1.6.2, so the footer holds
    // under any filter.
    Outcome::page(&VIEW, page, paging, filtered)
}

fn rows(movies: &[AsSent<Movie>]) -> Vec<[String; 7]> {
    movies
        .iter()
        .map(|m| {
            [
                m.radarr_id.to_string(),
                output::cell(m.title.as_ref()),
                output::cell(m.year.as_ref()),
                format::present_subtitles(m.subtitles.as_deref().unwrap_or_default()),
                format::missing_subtitles(m.missing_subtitles.as_deref().unwrap_or_default()),
                output::cell(m.profile_id.as_ref()),
                output::bool_label(m.monitored).to_string(),
            ]
        })
        .collect()
}

fn tag_rows(tags: &[AsSent<Tag>]) -> Vec<[String; 1]> {
    tags.iter().map(|tag| [tag.tag.clone()]).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{Subtitle, SubtitleLanguage};

    use bazarr_core::models::{MovieId, ProfileId};

    use super::*;
    use crate::test_support::{bare, sent};
    use serde_json::json;

    fn movies() -> Vec<AsSent<Movie>> {
        sent(&[
            Movie {
                radarr_id: MovieId::new(3).unwrap(),
                title: Some("Film".to_string()),
                year: Some("2020".to_string()),
                subtitles: Some(vec![Subtitle {
                    code2: Some("en".to_string()),
                    ..Subtitle::default()
                }]),
                missing_subtitles: Some(vec![SubtitleLanguage {
                    code2: Some("fr".to_string()),
                    forced: Some(true),
                    ..SubtitleLanguage::default()
                }]),
                profile_id: Some(ProfileId::new(2).unwrap()),
                monitored: Some(true),
                ..bare::<Movie>(json!({ "radarrId": 1 }))
            },
            bare::<Movie>(json!({ "radarrId": 1 })),
        ])
    }

    #[test]
    fn rows_leave_absent_fields_empty() {
        assert_eq!(
            rows(&movies()),
            vec![
                ["3", "Film", "2020", "en", "fr:forced", "2", "Yes"],
                ["1", "", "", "", "", "", ""],
            ]
        );
    }
}
