//! Body tests for the subtitle-edit tools: sync, translate, mods and extract,
//! each for an episode and a movie subtitle, plus the inputs each tool rejects
//! before any request.

use serde_json::json;

use bazarr_core::testing::request_of;
use bazarr_core::{
    Method, models::EpisodeId, models::MediaRef, models::MovieId, models::SubtitleFlags,
    models::SubtitleModOptions, models::SubtitleSyncOptions, models::SubtitleTranslateOptions,
    models::SyncRatio, models::TranslateSource,
};

use super::Coverage;
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    ("bazarr_sync_subtitles", sync_subtitles_for_an_episode),
    (
        "bazarr_sync_subtitles",
        sync_subtitles_for_a_movie_with_every_option,
    ),
    (
        "bazarr_sync_subtitles",
        sync_subtitles_sends_quality_options_and_explicit_false,
    ),
    (
        "bazarr_sync_subtitles",
        sync_subtitles_with_out_of_range_ratio_is_rejected_before_any_request,
    ),
    (
        "bazarr_translate_subtitles",
        translate_subtitles_for_an_episode,
    ),
    (
        "bazarr_translate_subtitles",
        translate_subtitles_for_a_movie,
    ),
    (
        "bazarr_translate_subtitles",
        translate_embedded_subtitles_sends_subtitles_id_without_path,
    ),
    (
        "bazarr_translate_subtitles",
        translate_subtitles_with_both_or_neither_source_is_rejected_before_any_request,
    ),
    (
        "bazarr_apply_subtitles_mod",
        apply_subtitles_mod_for_an_episode,
    ),
    (
        "bazarr_apply_subtitles_mod",
        apply_subtitles_mod_for_a_movie,
    ),
    (
        "bazarr_apply_subtitles_mod",
        apply_subtitles_mod_refuses_other_subtitle_actions_before_any_request,
    ),
    (
        "bazarr_extract_subtitles",
        extract_subtitles_refuses_a_zero_id_before_any_request,
    ),
    ("bazarr_extract_subtitles", extract_subtitles_for_an_episode),
    ("bazarr_extract_subtitles", extract_subtitles_for_a_movie),
];

#[tokio::test]
async fn sync_subtitles_for_an_episode() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_sync_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "language": "en",
                "path": "/tv/ep.en.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .sync(
                    MediaRef::Episode(EpisodeId::new(10).unwrap()),
                    "en",
                    "/tv/ep.en.srt",
                    &SubtitleSyncOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        ..Default::default()
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn sync_subtitles_for_a_movie_with_every_option() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_sync_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "language": "es",
                "path": "/movies/arrival.es.srt",
                "forced": true,
                "hi": true,
                "reference": "a:0",
                "max_offset_seconds": 60,
                "no_fix_framerate": true,
                "gss": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .sync(
                    MediaRef::Movie(MovieId::new(7).unwrap()),
                    "es",
                    "/movies/arrival.es.srt",
                    &SubtitleSyncOptions {
                        flags: SubtitleFlags {
                            forced: true,
                            hi: true,
                        },
                        reference: Some("a:0".to_owned()),
                        max_offset_seconds: Some(60),
                        no_fix_framerate: Some(true),
                        gss: Some(true),
                        ..Default::default()
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "sync_subtitles", "movieIds": [7], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn translate_subtitles_for_an_episode() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_translate_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "target_language": "es",
                "path": "/tv/ep.en.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .translate(
                    MediaRef::Episode(EpisodeId::new(10).unwrap()),
                    "es",
                    &TranslateSource::Path("/tv/ep.en.srt".to_owned()),
                    &SubtitleTranslateOptions {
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
    result.assert_receipt(&json!({"operation": "translate_subtitles", "episodeIds": [10], "count": 1, "queued": true}));
}

#[tokio::test]
async fn translate_subtitles_for_a_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_translate_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "target_language": "fr",
                "path": "/movies/arrival.en.srt",
                "hi": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .translate(
                    MediaRef::Movie(MovieId::new(7).unwrap()),
                    "fr",
                    &TranslateSource::Path("/movies/arrival.en.srt".to_owned()),
                    &SubtitleTranslateOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: true,
                        },
                        original_format: false,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "translate_subtitles", "movieIds": [7], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn apply_subtitles_mod_for_an_episode() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_apply_subtitles_mod",
            json!({
                "media_type": "episode",
                "id": 10,
                "mod_name": "remove_HI",
                "language": "en",
                "path": "/tv/ep.en.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .apply_mod(
                    MediaRef::Episode(EpisodeId::new(10).unwrap()),
                    &SubtitleModOptions {
                        mod_name: "remove_HI".parse().unwrap(),
                        language: "en".to_owned(),
                        path: "/tv/ep.en.srt".to_owned(),
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "apply_subtitles_mod", "episodeIds": [10], "count": 1, "queued": false}));
}

#[tokio::test]
async fn apply_subtitles_mod_for_a_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_apply_subtitles_mod",
            json!({
                "media_type": "movie",
                "id": 7,
                "mod_name": "OCR_fixes",
                "language": "es",
                "path": "/movies/arrival.es.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .apply_mod(
                    MediaRef::Movie(MovieId::new(7).unwrap()),
                    &SubtitleModOptions {
                        mod_name: "OCR_fixes".parse().unwrap(),
                        language: "es".to_owned(),
                        path: "/movies/arrival.es.srt".to_owned(),
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "apply_subtitles_mod", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn apply_subtitles_mod_refuses_other_subtitle_actions_before_any_request() {
    let harness = ToolHarness::start();

    for action in ["translate", "sync", "extract"] {
        let result = harness
            .call(
                "bazarr_apply_subtitles_mod",
                json!({
                    "media_type": "movie",
                    "id": 7,
                    "mod_name": action,
                    "language": "es",
                    "path": "/movies/arrival.es.srt"
                }),
            )
            .await;

        harness.expect_no_requests();
        let error = result.error_text();
        assert!(
            error.starts_with(
                "invalid_arguments: mod_name: unknown variant; expected one of `remove_HI`, "
            ),
            "{error}"
        );
    }
}

#[tokio::test]
async fn sync_subtitles_sends_quality_options_and_explicit_false() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_sync_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "language": "en",
                "path": "/tv/ep.en.srt",
                "gss": false,
                "no_fix_framerate": false,
                "quality_min_score": 0.5,
                "quality_max_offset_seconds": 30,
                "quality_max_framerate_deviation": 0.25
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .sync(
                    MediaRef::Episode(EpisodeId::new(10).unwrap()),
                    "en",
                    "/tv/ep.en.srt",
                    &SubtitleSyncOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        no_fix_framerate: Some(false),
                        gss: Some(false),
                        quality_min_score: Some(SyncRatio::try_from(0.5).unwrap()),
                        quality_max_offset_seconds: Some(30),
                        quality_max_framerate_deviation: Some(SyncRatio::try_from(0.25).unwrap()),
                        ..Default::default()
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn sync_subtitles_with_out_of_range_ratio_is_rejected_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_sync_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "language": "es",
                "path": "/movies/arrival.es.srt",
                "quality_min_score": 1.5
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(
        result.error_text(),
        "invalid_arguments: invalid quality_min_score: must be between 0.0 and 1.0"
    );
}

#[tokio::test]
async fn translate_embedded_subtitles_sends_subtitles_id_without_path() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_translate_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "target_language": "fr",
                "subtitles_id": 42,
                "original_format": true
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .translate(
                    MediaRef::Episode(EpisodeId::new(10).unwrap()),
                    "fr",
                    &TranslateSource::Embedded { subtitles_id: 42 },
                    &SubtitleTranslateOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        original_format: true,
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "translate_subtitles", "episodeIds": [10], "count": 1, "queued": true}));
}

#[tokio::test]
async fn translate_subtitles_with_both_or_neither_source_is_rejected_before_any_request() {
    for source in [
        json!({"path": "/tv/ep.en.srt", "subtitles_id": 42}),
        json!({}),
    ] {
        let harness = ToolHarness::start();
        harness.respond_no_content(Method::PATCH, "/api/subtitles");
        let mut arguments = json!({
            "media_type": "episode",
            "id": 10,
            "target_language": "es"
        });
        if let (Some(arguments), Some(source)) = (arguments.as_object_mut(), source.as_object()) {
            arguments.extend(source.clone());
        }

        let result = harness.call("bazarr_translate_subtitles", arguments).await;

        harness.expect_no_requests();
        assert_eq!(
            result.error_text(),
            "invalid_arguments: invalid source: exactly one of path or subtitles_id is required",
            "{source}"
        );
    }
}

#[tokio::test]
async fn extract_subtitles_for_an_episode() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_extract_subtitles",
            json!({
                "media_type": "episode",
                "id": 10,
                "subtitles_id": 42,
                "language": "es"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .extract(MediaRef::Episode(EpisodeId::new(10).unwrap()), 42, "es")
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "extract_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn extract_subtitles_for_a_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/subtitles");

    let result = harness
        .call(
            "bazarr_extract_subtitles",
            json!({
                "media_type": "movie",
                "id": 7,
                "subtitles_id": 5,
                "language": "en"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.subtitles()
                .extract(MediaRef::Movie(MovieId::new(7).unwrap()), 5, "en")
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "extract_subtitles", "movieIds": [7], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn extract_subtitles_refuses_a_zero_id_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_extract_subtitles",
            json!({"media_type": "movie", "id": 0, "subtitles_id": 5, "language": "en"}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid_arguments: id: invalid id: must be a positive integer"
    );
    harness.expect_no_requests();
}
