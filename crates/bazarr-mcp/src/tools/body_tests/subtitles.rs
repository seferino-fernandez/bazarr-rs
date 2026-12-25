//! Body tests for the subtitle tools: auto-download and delete.

use serde_json::json;

use bazarr_core::testing::request_of;
use bazarr_core::{
    Method, models::EpisodeId, models::MediaTarget, models::MovieId, models::SeriesId,
    models::SubtitleDeleteOptions, models::SubtitleFlags,
};

use super::Coverage;
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_download_subtitles",
        download_subtitles_for_an_episode_passes_the_flags,
    ),
    (
        "bazarr_download_subtitles",
        download_subtitles_for_a_movie_defaults_the_flags_to_false,
    ),
    (
        "bazarr_delete_subtitles",
        delete_subtitles_for_an_episode_sends_ids_and_path,
    ),
    (
        "bazarr_delete_subtitles",
        delete_subtitles_for_a_movie_sends_id_and_path,
    ),
    (
        "bazarr_download_subtitles",
        download_subtitles_for_an_episode_without_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_download_subtitles",
        download_subtitles_for_a_movie_with_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_delete_subtitles",
        delete_subtitles_for_an_episode_without_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_delete_subtitles",
        delete_subtitles_for_a_movie_with_series_id_is_refused_before_any_request,
    ),
];

#[tokio::test]
async fn download_subtitles_for_an_episode_passes_the_flags() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_download_subtitles",
            json!({"media_type": "episode", "id": 42, "series_id": 1, "language": "en", "hi": true}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .download(
                    MediaTarget::Episode {
                        series: SeriesId::new(1).unwrap(),
                        episode: EpisodeId::new(42).unwrap(),
                    },
                    "en",
                    SubtitleFlags {
                        forced: false,
                        hi: true,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "download_subtitles", "episodeIds": [42], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn download_subtitles_for_a_movie_defaults_the_flags_to_false() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_download_subtitles",
            json!({"media_type": "movie", "id": 7, "language": "es"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .download(
                    MediaTarget::Movie(MovieId::new(7).unwrap()),
                    "es",
                    SubtitleFlags {
                        forced: false,
                        hi: false,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "download_subtitles", "movieIds": [7], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn delete_subtitles_for_an_episode_sends_ids_and_path() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_delete_subtitles",
            json!({
                "media_type": "episode",
                "id": 42,
                "series_id": 1,
                "language": "en",
                "path": "/tv/bb/s01e01.en.srt",
                "forced": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .delete(
                    MediaTarget::Episode {
                        series: SeriesId::new(1).unwrap(),
                        episode: EpisodeId::new(42).unwrap(),
                    },
                    &SubtitleDeleteOptions {
                        language: "en".to_owned(),
                        flags: SubtitleFlags {
                            forced: true,
                            hi: false,
                        },
                        path: "/tv/bb/s01e01.en.srt".to_owned(),
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "delete_subtitles", "episodeIds": [42], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn delete_subtitles_for_a_movie_sends_id_and_path() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_delete_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "language": "es",
                "path": "/movies/arrival.es.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .delete(
                    MediaTarget::Movie(MovieId::new(7).unwrap()),
                    &SubtitleDeleteOptions {
                        language: "es".to_owned(),
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        path: "/movies/arrival.es.srt".to_owned(),
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "delete_subtitles", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn download_subtitles_for_an_episode_without_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_download_subtitles",
            json!({"media_type": "episode", "id": 42, "language": "en"}),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::EPISODE_NEEDS_SERIES_ID);
}

#[tokio::test]
async fn download_subtitles_for_a_movie_with_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_download_subtitles",
            json!({"media_type": "movie", "id": 7, "series_id": 1, "language": "es"}),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::MOVIE_TAKES_NO_SERIES_ID);
}

#[tokio::test]
async fn delete_subtitles_for_an_episode_without_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_delete_subtitles",
            json!({
                "media_type": "episode",
                "id": 42,
                "language": "en",
                "path": "/tv/bb/s01e01.en.srt"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::EPISODE_NEEDS_SERIES_ID);
}

#[tokio::test]
async fn delete_subtitles_for_a_movie_with_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_delete_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "series_id": 1,
                "language": "es",
                "path": "/movies/arrival.es.srt"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::MOVIE_TAKES_NO_SERIES_ID);
}
