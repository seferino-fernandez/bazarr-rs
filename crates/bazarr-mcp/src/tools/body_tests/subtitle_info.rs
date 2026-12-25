//! Body tests for the subtitle read tools: media tracks, guessit info and
//! paged cues.

use serde_json::{Value, json};

use bazarr_core::testing::{Canned, InMemory, fixtures, request_of};
use bazarr_core::{Method, models::EpisodeId, models::MediaRef, models::MovieId};

use super::Coverage;
use crate::config::McpConfig;
use crate::test_support::{SETTINGS, ToolHarness};
use crate::tools::Settings;

pub(super) const COVERAGE: Coverage = &[
    ("bazarr_list_media_tracks", list_media_tracks_for_an_episode),
    ("bazarr_list_media_tracks", list_media_tracks_for_a_movie),
    (
        "bazarr_list_media_tracks",
        list_media_tracks_rejects_both_ids_before_any_request,
    ),
    (
        "bazarr_guess_subtitles_info",
        guess_subtitles_info_repeats_the_filenames,
    ),
    (
        "bazarr_list_subtitles_cues",
        list_subtitles_cues_defaults_to_the_first_window,
    ),
    (
        "bazarr_list_subtitles_cues",
        list_subtitles_cues_default_window_fits_the_default_response_budget,
    ),
    (
        "bazarr_list_subtitles_cues",
        list_subtitles_cues_windows_with_start_and_length,
    ),
    (
        "bazarr_list_subtitles_cues",
        list_subtitles_cues_rejects_an_out_of_range_length_before_any_request,
    ),
    (
        "bazarr_list_subtitles_cues",
        list_subtitles_cues_windows_match_slices_of_the_whole_file,
    ),
];

/// Asserts `structured` is the mapped [`fixtures::SUBTITLES_TRACKS`].
fn assert_tracks(structured: &Value) {
    assert_eq!(structured["audio_tracks"][0]["stream"], "a:0");
    assert_eq!(
        structured["embedded_subtitles_tracks"][0]["hearing_impaired"],
        true
    );
    assert_eq!(
        structured["external_subtitles_tracks"][0]["path"],
        "/tv/ep.es.srt"
    );
}

#[tokio::test]
async fn list_media_tracks_for_an_episode() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/subtitles", fixtures::SUBTITLES_TRACKS);

    let result = harness
        .call(
            "bazarr_list_media_tracks",
            json!({"subtitles_path": "/tv/ep.en.srt", "sonarr_episode_id": 10}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .tracks(
                    "/tv/ep.en.srt",
                    Some(MediaRef::Episode(EpisodeId::new(10).unwrap())),
                )
                .await
        })
        .await,
    );
    assert_tracks(result.structured());
}

#[tokio::test]
async fn list_media_tracks_for_a_movie() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/subtitles", fixtures::SUBTITLES_TRACKS);

    let result = harness
        .call(
            "bazarr_list_media_tracks",
            json!({"subtitles_path": "/movies/arrival.en.srt", "radarr_movie_id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .tracks(
                    "/movies/arrival.en.srt",
                    Some(MediaRef::Movie(MovieId::new(7).unwrap())),
                )
                .await
        })
        .await,
    );
    assert_tracks(result.structured());
}

#[tokio::test]
async fn guess_subtitles_info_repeats_the_filenames() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/subtitles/info", fixtures::SUBTITLES_INFO);

    let result = harness
        .call(
            "bazarr_guess_subtitles_info",
            json!({"filenames": ["Show.S01E02.en.srt", "Movie.2016.es.srt"]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .info(["Show.S01E02.en.srt", "Movie.2016.es.srt"])
                .await
        })
        .await,
    );
    let info = result.structured();
    assert_eq!(info["count"], 2);
    assert_eq!(info["items"][0]["subtitle_language"], "English");
    assert_eq!(info["items"][0]["season"], 1);
    assert_eq!(info["items"][0]["episode"], 2);
    assert_eq!(info["items"][1]["filename"], "Movie.2016.es.srt");
}

#[tokio::test]
async fn list_subtitles_cues_defaults_to_the_first_window() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/subtitles/contents",
        fixtures::SUBTITLES_CONTENTS_MANY,
    );

    let result = harness
        .call(
            "bazarr_list_subtitles_cues",
            json!({"subtitle_path": "/tv/ep.en.srt"}),
        )
        .await;

    harness
        .expect_request(request_of(async |c| c.subtitles().contents("/tv/ep.en.srt").await).await);
    assert_eq!(result.structured(), &whole_file_page(0, 7).await);
    assert_eq!(result.structured()["next_start"], json!(null));
}

/// A call without `length` must work on an ordinary file: here a feature
/// film's, with 40 characters of text in every cue.
#[tokio::test]
async fn list_subtitles_cues_default_window_fits_the_default_response_budget() {
    let harness = ToolHarness::with(Settings {
        max_response_bytes: McpConfig::default().max_response_bytes,
        ..SETTINGS
    });
    let time = json!({
        "hours": 1, "minutes": 23, "seconds": 45, "total_seconds": 5025, "microseconds": 678_000
    });
    let cues: Vec<_> = (1001..=1300)
        .map(|index| {
            json!({
                "index": index,
                "content": "x".repeat(40),
                "proprietary": "",
                "start": time,
                "end": time,
            })
        })
        .collect();
    harness.respond_json(
        Method::GET,
        "/api/subtitles/contents",
        &json!({ "data": cues }),
    );

    let result = harness
        .call(
            "bazarr_list_subtitles_cues",
            json!({"subtitle_path": "/movies/film.en.srt"}),
        )
        .await;

    assert_eq!(result.structured()["count"], 100);
    assert_eq!(result.structured()["next_start"], 100);
}

#[tokio::test]
async fn list_subtitles_cues_windows_with_start_and_length() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/subtitles/contents",
        fixtures::SUBTITLES_CONTENTS_MANY,
    );

    let result = harness
        .call(
            "bazarr_list_subtitles_cues",
            json!({"subtitle_path": "/tv/ep.en.srt", "start": 1, "length": 1}),
        )
        .await;

    // Bazarr has no server-side paging here: the window is cut locally.
    harness
        .expect_request(request_of(async |c| c.subtitles().contents("/tv/ep.en.srt").await).await);
    assert_eq!(result.structured(), &whole_file_page(1, 1).await);
    assert_eq!(result.structured()["next_start"], 2);
}

#[tokio::test]
async fn list_media_tracks_rejects_both_ids_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/subtitles", fixtures::SUBTITLES_TRACKS);

    let result = harness
        .call(
            "bazarr_list_media_tracks",
            json!({
                "subtitles_path": "/tv/ep.en.srt",
                "sonarr_episode_id": 10,
                "radarr_movie_id": 7
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(
        result.error_text(),
        "invalid_arguments: give at most one of sonarr_episode_id and radarr_movie_id"
    );
}

#[tokio::test]
async fn list_subtitles_cues_rejects_an_out_of_range_length_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/subtitles/contents",
        fixtures::SUBTITLES_CONTENTS_MANY,
    );

    let result = harness
        .call(
            "bazarr_list_subtitles_cues",
            json!({"subtitle_path": "/tv/ep.en.srt", "length": 1001}),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(
        result.error_text(),
        "invalid_arguments: length must be between 1 and 1000"
    );
}

/// The page for `[start, start + length)` cut out of the whole file's cues.
async fn whole_file_page(start: usize, length: usize) -> Value {
    let upstream = InMemory::new();
    upstream.respond(
        Method::GET,
        "/api/subtitles/contents",
        Canned::ok(fixtures::SUBTITLES_CONTENTS_MANY),
    );
    let cues = upstream
        .client()
        .subtitles()
        .contents("/tv/ep.en.srt")
        .await
        .expect("fixture decodes");
    let total = cues.len();
    let window: Vec<_> = cues.into_iter().skip(start).take(length).collect();
    let count = window.len();
    let end = start.saturating_add(count);
    json!({
        "cues": window,
        "start": start,
        "count": count,
        "total": total,
        "next_start": (count > 0 && end < total).then_some(end),
    })
}

#[tokio::test]
async fn list_subtitles_cues_windows_match_slices_of_the_whole_file() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/subtitles/contents",
        fixtures::SUBTITLES_CONTENTS_MANY,
    );
    // The start, the middle, a partial end, an exact end, the end itself,
    // and past the end.
    for (start, length) in [(0, 3), (2, 3), (5, 3), (4, 3), (7, 3), (10, 3)] {
        let result = harness
            .call(
                "bazarr_list_subtitles_cues",
                json!({"subtitle_path": "/tv/ep.en.srt", "start": start, "length": length}),
            )
            .await;
        assert_eq!(
            result.structured(),
            &whole_file_page(start, length).await,
            "start {start}, length {length}"
        );
    }
}
