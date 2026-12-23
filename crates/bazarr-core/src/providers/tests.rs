use super::*;
use crate::models::MediaRef;
use crate::models::{EpisodeId, MovieId};
use crate::test_support::*;

#[test]
fn decodes_provider_search_results_with_string_flags() {
    let episode_results = decode(
        &build::providers_search(MediaRef::Episode(EpisodeId::new(10).unwrap())),
        "providers_search_episode",
    );
    assert_eq!(episode_results.len(), 1);
    let result = &episode_results[0];
    assert_eq!(result.provider.as_deref(), Some("opensubtitles"));
    assert_eq!(result.subtitle.as_deref(), Some("gASVLQAAAA==opaque-blob"));
    assert_eq!(result.score, Some(120));
    // Marshaled as strings, never booleans.
    assert_eq!(result.hearing_impaired.as_deref(), Some("False"));
    assert_eq!(result.original_format.as_deref(), Some("True"));
    assert_eq!(
        result.matches.as_deref(),
        Some(&["series".to_owned(), "year".to_owned()][..])
    );

    let movie_results = decode(
        &build::providers_search(MediaRef::Movie(MovieId::new(7).unwrap())),
        "providers_search_movie",
    );
    assert_eq!(movie_results[0].score, Some(98));
    assert_eq!(movie_results[0].original_format.as_deref(), Some("True"));
}

#[test]
fn decodes_provider_status() {
    let providers = decode(&build::providers_status(), "providers_status");
    assert_eq!(providers.len(), 2);
    assert_eq!(providers[0].name.as_deref(), Some("opensubtitles"));
    assert_eq!(providers[1].status.as_deref(), Some("Throttled"));

    let history = decode(&build::providers_in_history(), "providers_status_history");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].name.as_deref(), Some("opensubtitlescom"));
    assert_eq!(history[0].status.as_deref(), Some("History"));
    assert_eq!(history[0].retry.as_deref(), Some("-"));
}
