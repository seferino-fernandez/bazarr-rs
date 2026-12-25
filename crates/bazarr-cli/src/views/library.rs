//! The views of `library search` and its `search` shortcut, and of the
//! library operations the `series` and `movies` commands share.

use bazarr_catalog::ops::library::{
    self, ClearProfileParams, LibraryKindParams, LibraryPage, ListLibraryParams,
    SearchLibraryParams,
};
use bazarr_core::models::{AsSent, LibraryKind, LibrarySearchResult, Tag};

use super::profiles::clear_profile_description;
use super::{View, movie, receipt_views, series};
use crate::output::Outcome;
use crate::output::{self, ListView};

/// Column headers, shared by table and CSV output.
const HEADERS: [&str; 4] = ["Type", "Id", "Title", "Year"];

const VIEW: ListView<[AsSent<LibrarySearchResult>], 4> = ListView {
    headers: HEADERS,
    rows,
    empty: "No matching series or movies.",
};

impl View for library::SearchLibrary {
    fn outcome(output: Vec<AsSent<LibrarySearchResult>>, _params: &SearchLibraryParams) -> Outcome {
        Outcome::list(&VIEW, output, |items| items)
    }
}

receipt_views!(
    library::ScanDisk,
    library::SearchMissing,
    library::SyncMetadata,
    library::SearchWanted,
    library::SetProfile,
    library::ClearProfile => |params: &ClearProfileParams| match params.media_type {
        LibraryKind::Series => clear_profile_description(
            "series",
            "series",
            params.series_ids.as_deref().unwrap_or_default(),
        ),
        LibraryKind::Movie => clear_profile_description(
            "movie",
            "movies",
            params.movie_ids.as_deref().unwrap_or_default(),
        ),
    },
);

impl View for library::ListLibrary {
    fn outcome(output: LibraryPage, params: &ListLibraryParams) -> Outcome {
        let filtered = is_filtered(params);
        match output {
            LibraryPage::Series { page } => series::render(page, params.paging, filtered),
            LibraryPage::Movie { page } => movie::render(page, params.paging, filtered),
        }
    }
}

/// Returns whether `params` narrow the list, so that a list without rows does
/// not mean an empty library.
fn is_filtered(params: &ListLibraryParams) -> bool {
    let ListLibraryParams {
        media_type: _,
        paging: _,
        sort_by: _,
        sort_order: _,
        series_ids,
        movie_ids,
        monitored,
        profile_id,
        no_profile,
        missing,
        audio_language,
        tags,
    } = params;
    series_ids.is_some()
        || movie_ids.is_some()
        || monitored.is_some()
        || profile_id.is_some()
        || *no_profile
        || missing.is_some()
        || audio_language.is_some()
        || !tags.is_empty()
}

impl View for library::ListTags {
    fn outcome(output: Vec<AsSent<Tag>>, params: &LibraryKindParams) -> Outcome {
        let view = match params.media_type {
            LibraryKind::Series => &series::TAGS_VIEW,
            LibraryKind::Movie => &movie::TAGS_VIEW,
        };
        Outcome::list(view, output, |items| items)
    }
}

fn rows(results: &[AsSent<LibrarySearchResult>]) -> Vec<[String; 4]> {
    results
        .iter()
        .map(|r| {
            [
                r.kind().map_or_default(|k| k.as_str().to_string()),
                r.id().map_or_default(|id| id.to_string()),
                output::cell(r.title.as_ref()),
                output::cell(r.year.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::sent;

    fn results() -> Vec<AsSent<LibrarySearchResult>> {
        sent(&[
            LibrarySearchResult {
                title: Some("Breaking Bad".to_string()),
                year: Some("2008".to_string()),
                sonarr_series_id: Some(bazarr_core::models::SeriesId::new(12).unwrap()),
                radarr_id: None,
                poster: Some("/images/series/MediaCover/12/poster-250.jpg".to_string()),
            },
            LibrarySearchResult {
                title: Some("El Camino: A Breaking Bad Movie".to_string()),
                year: None,
                sonarr_series_id: None,
                radarr_id: Some(bazarr_core::models::MovieId::new(7).unwrap()),
                poster: None,
            },
            LibrarySearchResult {
                title: Some(String::new()),
                year: None,
                sonarr_series_id: None,
                radarr_id: None,
                poster: None,
            },
        ])
    }

    #[test]
    fn rows_name_the_kind_and_id_and_leave_absent_fields_empty() {
        assert_eq!(
            rows(&results()),
            vec![
                ["series", "12", "Breaking Bad", "2008"],
                ["movie", "7", "El Camino: A Breaking Bad Movie", ""],
                ["", "", "", ""],
            ]
        );
    }
}
