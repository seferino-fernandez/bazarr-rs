//! The views of the provider operations: `providers list` and `reset`, and
//! the `subtitles search` and `subtitles grab` leaves of `episodes` and
//! `movies`.

use bazarr_catalog::ops::providers::{self, ListProvidersParams, SearchSubtitleParams};
use bazarr_core::models::{AsSent, ProviderSearchResult, ProviderStatus};

use super::{View, receipt_views};
use crate::output::Outcome;
use crate::output::{self, ListView};

const HEADERS: [&str; 8] = [
    "Score", "Provider", "Lang", "HI", "Forced", "Uploader", "Release", "Subtitle",
];

const VIEW: ListView<[AsSent<ProviderSearchResult>], 8> = ListView {
    headers: HEADERS,
    rows,
    empty: "No provider results.",
};

/// Renders provider search results. In table mode the opaque `Subtitle` blob is
/// truncated by the table; use `--output json` to copy the full id for a grab.
impl View for providers::SearchSubtitles {
    fn outcome(
        output: Vec<AsSent<ProviderSearchResult>>,
        _params: &SearchSubtitleParams,
    ) -> Outcome {
        Outcome::list(&VIEW, output, |items| items)
    }
}

fn rows(results: &[AsSent<ProviderSearchResult>]) -> Vec<[String; 8]> {
    results
        .iter()
        .map(|r| {
            [
                output::cell(r.score.as_ref()),
                output::cell(r.provider.as_ref()),
                output::cell(r.language.as_ref()),
                output::cell(r.hearing_impaired.as_ref()),
                output::cell(r.forced.as_ref()),
                output::cell(r.uploader.as_ref()),
                r.release_info.as_deref().unwrap_or_default().join(" "),
                output::cell(r.subtitle.as_ref()),
            ]
        })
        .collect()
}

const STATUS_HEADERS: [&str; 3] = ["Provider", "Status", "Retry"];

const STATUS_VIEW: ListView<[AsSent<ProviderStatus>], 3> = ListView {
    headers: STATUS_HEADERS,
    rows: status_rows,
    empty: "No providers configured.",
};

impl View for providers::ListProviders {
    fn outcome(output: Vec<AsSent<ProviderStatus>>, _params: &ListProvidersParams) -> Outcome {
        Outcome::list(&STATUS_VIEW, output, |items| items)
    }
}

receipt_views!(providers::ResetProviders, providers::GrabSubtitles);

fn status_rows(providers: &[AsSent<ProviderStatus>]) -> Vec<[String; 3]> {
    providers
        .iter()
        .map(|p| {
            [
                output::cell(p.name.as_ref()),
                output::cell(p.status.as_ref()),
                output::cell(p.retry.as_ref()),
            ]
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::test_support::sent;

    fn results() -> Vec<AsSent<ProviderSearchResult>> {
        sent(&[
            ProviderSearchResult {
                score: Some(95),
                provider: Some("opensubtitles".to_string()),
                language: Some("en".to_string()),
                hearing_impaired: Some("False".to_string()),
                forced: Some("False".to_string()),
                uploader: Some("bob".to_string()),
                release_info: Some(vec!["Show.S01E02".to_string(), "WEB".to_string()]),
                subtitle: Some("blob".to_string()),
                ..ProviderSearchResult::default()
            },
            ProviderSearchResult::default(),
        ])
    }

    fn providers() -> Vec<AsSent<ProviderStatus>> {
        sent(&[
            ProviderStatus {
                name: Some("podnapisi".to_string()),
                status: Some("Throttled".to_string()),
                retry: Some("in 1 hour".to_string()),
            },
            ProviderStatus::default(),
        ])
    }

    #[test]
    fn rows_join_release_info_and_leave_absent_fields_empty() {
        assert_eq!(
            rows(&results()),
            vec![
                [
                    "95",
                    "opensubtitles",
                    "en",
                    "False",
                    "False",
                    "bob",
                    "Show.S01E02 WEB",
                    "blob",
                ],
                ["", "", "", "", "", "", "", ""],
            ]
        );
    }

    #[test]
    fn status_rows_leave_absent_fields_empty() {
        assert_eq!(
            status_rows(&providers()),
            vec![["podnapisi", "Throttled", "in 1 hour"], ["", "", ""]]
        );
    }
}
