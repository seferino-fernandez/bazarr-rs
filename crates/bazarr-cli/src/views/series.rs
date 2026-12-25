//! How series render: the tables of `series list` and `series tags list`.

use bazarr_core::models::{AsSent, Page, Paging, Series, Tag};

use crate::output::Outcome;
use crate::output::{self, ListView};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 7] = [
    "ID",
    "Title",
    "Year",
    "Files",
    "Missing",
    "Profile",
    "Monitored",
];

const VIEW: ListView<[AsSent<Series>], 7> = ListView {
    headers: HEADERS,
    rows,
    empty: "No series in the library.",
};

/// Column header for `series tags list`, shared by table and CSV output.
const TAG_HEADERS: [&str; 1] = ["Tag"];

pub(super) const TAGS_VIEW: ListView<[AsSent<Tag>], 1> = ListView {
    headers: TAG_HEADERS,
    rows: tag_rows,
    empty: "No series tags.",
};

pub(super) fn render(page: Page<AsSent<Series>>, paging: Paging, filtered: bool) -> Outcome {
    // `total` counts the filtered rows on Bazarr 1.6.2, so the footer holds
    // under any filter.
    Outcome::page(&VIEW, page, paging, filtered)
}

fn rows(series: &[AsSent<Series>]) -> Vec<[String; 7]> {
    series
        .iter()
        .map(|s| {
            [
                s.sonarr_series_id.to_string(),
                output::cell(s.title.as_ref()),
                output::cell(s.year.as_ref()),
                output::cell(s.episode_file_count.as_ref()),
                output::cell(s.episode_missing_count.as_ref()),
                output::cell(s.profile_id.as_ref()),
                output::bool_label(s.monitored).to_string(),
            ]
        })
        .collect()
}

fn tag_rows(tags: &[AsSent<Tag>]) -> Vec<[String; 1]> {
    tags.iter().map(|tag| [tag.tag.clone()]).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use bazarr_core::models::{ProfileId, SeriesId};

    use super::*;
    use crate::test_support::{bare, sent};
    use serde_json::json;

    fn series() -> Vec<AsSent<Series>> {
        sent(&[
            Series {
                sonarr_series_id: SeriesId::new(5).unwrap(),
                title: Some("Show".to_string()),
                year: Some("2019".to_string()),
                episode_file_count: Some(10),
                episode_missing_count: Some(2),
                profile_id: Some(ProfileId::new(1).unwrap()),
                monitored: Some(true),
                ..bare::<Series>(json!({ "sonarrSeriesId": 1 }))
            },
            bare::<Series>(json!({ "sonarrSeriesId": 1 })),
        ])
    }

    #[test]
    fn rows_leave_absent_fields_empty() {
        assert_eq!(
            rows(&series()),
            vec![
                ["5", "Show", "2019", "10", "2", "1", "Yes"],
                ["1", "", "", "", "", "", ""],
            ]
        );
    }
}
