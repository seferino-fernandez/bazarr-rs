//! Body tests for the upload tools: the typed core call carries the target,
//! flags and file read from the host.

use std::assert_matches;

use serde_json::json;

use bazarr_core::testing::{RecordedBody, request_of};
use bazarr_core::{
    Method, models::EpisodeId, models::MediaTarget, models::MovieId, models::SeriesId,
    models::SubtitleFlags, models::SubtitleUpload,
};

use super::Coverage;
use crate::test_support::{SUBTITLE_BYTES, TempDir, ToolHarness};

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_upload_subtitles",
        upload_subtitles_for_an_episode_passes_the_file,
    ),
    (
        "bazarr_upload_subtitles",
        upload_subtitles_for_a_movie_passes_the_file,
    ),
    (
        "bazarr_upload_subtitles",
        upload_subtitles_for_an_episode_without_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_upload_subtitles",
        upload_subtitles_for_a_movie_with_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_upload_subtitles",
        upload_subtitles_refuses_a_file_without_a_subtitle_extension_before_any_request,
    ),
];

/// A path that does not exist. The refusal tests pass it so they also prove the
/// tool checks its target before it reads `file_path`: a read would fail first,
/// with a different error.
const MISSING_FILE: &str = "/nonexistent/bazarr-rs/upload.en.srt";

#[tokio::test]
async fn upload_subtitles_for_an_episode_passes_the_file() {
    let dir = TempDir::new();
    let file = dir.subtitle("episode.en.srt");
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_upload_subtitles",
            json!({
                "media_type": "episode",
                "id": 2,
                "series_id": 1,
                "language": "en",
                "file_path": file.to_str().expect("utf-8 temp path"),
                "forced": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .upload(
                    MediaTarget::Episode {
                        series: SeriesId::new(1).unwrap(),
                        episode: EpisodeId::new(2).unwrap(),
                    },
                    "en",
                    SubtitleFlags {
                        forced: true,
                        hi: false,
                    },
                    SubtitleUpload::from_path(&file).unwrap(),
                )
                .await
        })
        .await,
    );
    assert_matches!(
        harness.recorded_requests().as_slice(),
        [request] if matches!(
            &request.body,
            RecordedBody::Multipart { filename, bytes, .. }
                if filename == "episode.en.srt" && bytes == SUBTITLE_BYTES
        )
    );
    result.assert_receipt(
        &json!({"operation": "upload_subtitles", "episodeIds": [2], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn upload_subtitles_for_a_movie_passes_the_file() {
    let dir = TempDir::new();
    let file = dir.subtitle("movie.es.srt");
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_upload_subtitles",
            json!({
                "media_type": "movie",
                "id": 3,
                "language": "es",
                "file_path": file.to_str().expect("utf-8 temp path"),
                "hi": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .upload(
                    MediaTarget::Movie(MovieId::new(3).unwrap()),
                    "es",
                    SubtitleFlags {
                        forced: false,
                        hi: true,
                    },
                    SubtitleUpload::from_path(&file).unwrap(),
                )
                .await
        })
        .await,
    );
    assert_matches!(
        harness.recorded_requests().as_slice(),
        [request] if matches!(
            &request.body,
            RecordedBody::Multipart { filename, bytes, .. }
                if filename == "movie.es.srt" && bytes == SUBTITLE_BYTES
        )
    );
    result.assert_receipt(
        &json!({"operation": "upload_subtitles", "movieIds": [3], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn upload_subtitles_for_an_episode_without_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/episodes/subtitles");

    let result = harness
        .call(
            "bazarr_upload_subtitles",
            json!({
                "media_type": "episode",
                "id": 2,
                "language": "en",
                "file_path": MISSING_FILE
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::EPISODE_NEEDS_SERIES_ID);
}

#[tokio::test]
async fn upload_subtitles_for_a_movie_with_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_upload_subtitles",
            json!({
                "media_type": "movie",
                "id": 3,
                "series_id": 1,
                "language": "es",
                "file_path": MISSING_FILE
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::MOVIE_TAKES_NO_SERIES_ID);
}

#[tokio::test]
async fn upload_subtitles_refuses_a_file_without_a_subtitle_extension_before_any_request() {
    let dir = TempDir::new();
    let binary = dir.subtitle("anywhere.bin");
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies/subtitles");

    let result = harness
        .call(
            "bazarr_upload_subtitles",
            json!({
                "media_type": "movie",
                "id": 3,
                "language": "en",
                "file_path": binary.to_str().expect("utf-8 temp path"),
            }),
        )
        .await;

    harness.expect_no_requests();
    let error = result.error_text();
    assert!(error.contains("unsupported extension"), "{error}");
}
