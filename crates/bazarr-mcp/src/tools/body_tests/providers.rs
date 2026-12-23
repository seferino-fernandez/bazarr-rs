//! Body tests for the provider tools: manual search, grab, status and reset.

use bazarr_core::testing::{Canned, fixtures};
use serde_json::json;

use bazarr_core::testing::request_of;
use bazarr_core::{
    Method, models::EpisodeId, models::MediaRef, models::MediaTarget, models::MovieId,
    models::ProviderGrabOptions, models::ProviderSubtitle, models::SeriesId, models::SubtitleFlags,
};

use super::Coverage;
use crate::test_support::{ToolHarness, fixture_json};

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_search_subtitles",
        search_subtitles_for_an_episode_wraps_the_results,
    ),
    (
        "bazarr_search_subtitles",
        search_subtitles_for_a_movie_wraps_the_results,
    ),
    (
        "bazarr_grab_subtitles",
        grab_subtitles_for_an_episode_passes_the_options,
    ),
    (
        "bazarr_grab_subtitles",
        grab_subtitles_for_a_movie_defaults_the_flags_to_false,
    ),
    (
        "bazarr_grab_subtitles",
        grab_subtitles_for_a_movie_surfaces_a_plain_text_500,
    ),
    (
        "bazarr_list_providers",
        list_providers_wraps_the_status_rows,
    ),
    (
        "bazarr_list_providers",
        list_providers_history_sends_history,
    ),
    (
        "bazarr_reset_providers",
        reset_providers_calls_the_core_reset,
    ),
    (
        "bazarr_grab_subtitles",
        grab_subtitles_for_an_episode_without_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_grab_subtitles",
        grab_subtitles_for_a_movie_with_series_id_is_refused_before_any_request,
    ),
];

#[tokio::test]
async fn search_subtitles_for_an_episode_wraps_the_results() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/providers/episodes",
        fixtures::PROVIDERS_SEARCH_EPISODE,
    );

    let result = harness
        .call(
            "bazarr_search_subtitles",
            json!({"media_type": "episode", "id": 10, "verbose": true}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Episode(EpisodeId::new(10).unwrap()))
                .await
        })
        .await,
    );
    let results = result.structured();
    assert_eq!(results["count"], 1);
    assert_eq!(
        results["items"],
        fixture_json(fixtures::PROVIDERS_SEARCH_EPISODE)["data"]
    );
}

#[tokio::test]
async fn search_subtitles_for_a_movie_wraps_the_results() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/providers/movies",
        fixtures::PROVIDERS_SEARCH_MOVIE,
    );

    let result = harness
        .call(
            "bazarr_search_subtitles",
            json!({"media_type": "movie", "id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Movie(MovieId::new(7).unwrap()))
                .await
        })
        .await,
    );
    let results = result.structured();
    assert_eq!(results["count"], 1);
    assert_eq!(results["items"][0]["subtitle"], "gASVLQAAAA==opaque-blob");
    assert_eq!(results["items"][0]["score"], 98);
    assert_eq!(
        results["items"][0]["release_info"],
        json!(["Arrival.2016.1080p"])
    );
}

#[tokio::test]
async fn grab_subtitles_for_an_episode_passes_the_options() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/providers/episodes");

    let result = harness
        .call(
            "bazarr_grab_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "series_id": 1,
                "provider": "opensubtitles",
                "subtitle": "gASVLQAAAA==opaque-blob",
                "hi": true,
                "original_format": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.providers()
                .grab(
                    MediaTarget::Episode {
                        series: SeriesId::new(1).unwrap(),
                        episode: EpisodeId::new(10).unwrap(),
                    },
                    &ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "gASVLQAAAA==opaque-blob".to_owned(),
                    },
                    &ProviderGrabOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: true,
                        },
                        original_format: true,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "grab_subtitles", "episodeIds": [10], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn grab_subtitles_for_a_movie_defaults_the_flags_to_false() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/providers/movies");

    let result = harness
        .call(
            "bazarr_grab_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "provider": "opensubtitles",
                "subtitle": "gASVLQAAAA==opaque-blob"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.providers()
                .grab(
                    MediaTarget::Movie(MovieId::new(7).unwrap()),
                    &ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "gASVLQAAAA==opaque-blob".to_owned(),
                    },
                    &ProviderGrabOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        original_format: false,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "grab_subtitles", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn grab_subtitles_for_a_movie_surfaces_a_plain_text_500() {
    let harness = ToolHarness::start();
    harness.respond(
        Method::POST,
        "/api/providers/movies",
        Canned::status(500.try_into().unwrap(), "provider timed out"),
    );

    let result = harness
        .call(
            "bazarr_grab_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "provider": "opensubtitles",
                "subtitle": "gASVLQAAAA==opaque-blob"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.providers()
                .grab(
                    MediaTarget::Movie(MovieId::new(7).unwrap()),
                    &ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "gASVLQAAAA==opaque-blob".to_owned(),
                    },
                    &ProviderGrabOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        original_format: false,
                    },
                )
                .await
        })
        .await,
    );
    assert_eq!(
        result.error_text(),
        "Bazarr rejected the request (HTTP 500): provider timed out"
    );
}

#[tokio::test]
async fn list_providers_wraps_the_status_rows() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/providers", fixtures::PROVIDERS_STATUS);

    let result = harness.call("bazarr_list_providers", json!({})).await;

    harness.expect_request(request_of(async |c| c.providers().status().await).await);
    assert_eq!(
        result.structured(),
        &json!({
            "items": fixture_json(fixtures::PROVIDERS_STATUS)["data"],
            "count": 2,
            "page": 1,
            "page_size": 25,
            "total_records": 2
        })
    );
}

#[tokio::test]
async fn list_providers_history_sends_history() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/providers",
        fixtures::PROVIDERS_STATUS_HISTORY,
    );

    let result = harness
        .call("bazarr_list_providers", json!({"history": true}))
        .await;

    harness.expect_request(request_of(async |c| c.providers().in_history().await).await);
    assert_eq!(
        result.structured(),
        &json!({
            "items": fixture_json(fixtures::PROVIDERS_STATUS_HISTORY)["data"],
            "count": 1,
            "page": 1,
            "page_size": 25,
            "total_records": 1
        })
    );
}

#[tokio::test]
async fn reset_providers_calls_the_core_reset() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/providers");

    let result = harness.call("bazarr_reset_providers", json!({})).await;

    harness.expect_request(request_of(async |c| c.providers().reset().await).await);
    result.assert_receipt(&json!({"operation": "reset_providers", "count": 0, "queued": false}));
}

#[tokio::test]
async fn grab_subtitles_for_an_episode_without_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/providers/episodes");

    let result = harness
        .call(
            "bazarr_grab_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "provider": "opensubtitles",
                "subtitle": "gASVLQAAAA==opaque-blob"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::EPISODE_NEEDS_SERIES_ID);
}

#[tokio::test]
async fn grab_subtitles_for_a_movie_with_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/providers/movies");

    let result = harness
        .call(
            "bazarr_grab_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "series_id": 1,
                "provider": "opensubtitles",
                "subtitle": "gASVLQAAAA==opaque-blob"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::MOVIE_TAKES_NO_SERIES_ID);
}
