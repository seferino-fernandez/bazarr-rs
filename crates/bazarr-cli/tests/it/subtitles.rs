//! `bazarr subtitles ...` against a mock Bazarr: the request each command
//! sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::EpisodeId, models::MediaRef, models::MovieId, models::SubtitleFlags,
    models::SubtitleModOptions, models::SubtitleSyncOptions, models::SubtitleTranslateOptions,
    models::SyncRatio, models::TranslateSource,
};

use crate::common::{MemoryBazarr, assert_write, cells, fixture_json};
use serde_json::json;

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_type_episode_sends_episode_and_default_options() {
    let expected = request_of(async |c| {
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "sync",
            "--yes",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "en",
            "--path",
            "/tv/ep.en.srt",
        ],
        &json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued sync_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_type_movie_sends_movie() {
    let expected = request_of(async |c| {
        c.subtitles()
            .sync(
                MediaRef::Movie(MovieId::new(3).unwrap()),
                "fr",
                "/movies/Arrival.fr.srt",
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "sync",
            "--yes",
            "--type",
            "movie",
            "--id",
            "3",
            "--language",
            "fr",
            "--path",
            "/movies/Arrival.fr.srt",
        ],
        &json!({"operation": "sync_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        "Queued sync_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_option_flags_reach_core() {
    let expected = request_of(async |c| {
        c.subtitles()
            .sync(
                MediaRef::Episode(EpisodeId::new(10).unwrap()),
                "en",
                "/tv/ep.en.srt",
                &SubtitleSyncOptions {
                    flags: SubtitleFlags {
                        forced: true,
                        hi: true,
                    },
                    reference: Some("a:0".to_owned()),
                    max_offset_seconds: Some(120),
                    no_fix_framerate: Some(true),
                    gss: Some(true),
                    ..Default::default()
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "sync",
            "--yes",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "en",
            "--path",
            "/tv/ep.en.srt",
            "--forced",
            "--hi",
            "--reference",
            "a:0",
            "--max-offset-seconds",
            "120",
            "--gss",
            "--no-fix-framerate",
        ],
        &json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued sync_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_type_episode_sends_target_language() {
    let expected = request_of(async |c| {
        c.subtitles()
            .translate(
                MediaRef::Episode(EpisodeId::new(10).unwrap()),
                "es",
                &TranslateSource::Path("/tv/ep.en.srt".to_owned()),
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "translate",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "es",
            "--path",
            "/tv/ep.en.srt",
            "--hi",
        ],
        &json!({"operation": "translate_subtitles", "episodeIds": [10], "count": 1, "queued": true}), "Queued translate_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_type_movie_sends_movie() {
    let expected = request_of(async |c| {
        c.subtitles()
            .translate(
                MediaRef::Movie(MovieId::new(3).unwrap()),
                "de",
                &TranslateSource::Path("/movies/Arrival.en.srt".to_owned()),
                &SubtitleTranslateOptions {
                    flags: SubtitleFlags {
                        forced: true,
                        hi: false,
                    },
                    original_format: false,
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "translate",
            "--type",
            "movie",
            "--id",
            "3",
            "--language",
            "de",
            "--path",
            "/movies/Arrival.en.srt",
            "--forced",
        ],
        &json!({"operation": "translate_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        "Queued translate_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_embedded_sends_subtitles_id_and_original_format() {
    let expected = request_of(async |c| {
        c.subtitles()
            .translate(
                MediaRef::Movie(MovieId::new(3).unwrap()),
                "de",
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "translate",
            "--type",
            "movie",
            "--id",
            "3",
            "--language",
            "de",
            "--subtitles-id",
            "42",
            "--original-format",
        ],
        &json!({"operation": "translate_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        "Queued translate_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_extract_episode_sends_subtitles_id_without_path() {
    let expected = request_of(async |c| {
        c.subtitles()
            .extract(MediaRef::Episode(EpisodeId::new(10).unwrap()), 42, "es")
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "extract",
            "--type",
            "episode",
            "--id",
            "10",
            "--subtitles-id",
            "42",
            "--language",
            "es",
        ],
        &json!({"operation": "extract_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued extract_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_extract_movie_sends_movie() {
    let expected = request_of(async |c| {
        c.subtitles()
            .extract(MediaRef::Movie(MovieId::new(3).unwrap()), 7, "en")
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "extract",
            "--type",
            "movie",
            "--id",
            "3",
            "--subtitles-id",
            "7",
            "--language",
            "en",
        ],
        &json!({"operation": "extract_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        "Queued extract_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_quality_and_explicit_false_flags_reach_core() {
    let expected = request_of(async |c| {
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "sync",
            "--yes",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "en",
            "--path",
            "/tv/ep.en.srt",
            "--no-gss",
            "--fix-framerate",
            "--quality-min-score",
            "0.5",
            "--quality-max-offset-seconds",
            "30",
            "--quality-max-framerate-deviation",
            "0.25",
        ],
        &json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued sync_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_out_of_range_quality_ratio_sends_no_request() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "sync",
                "--yes",
                "--type",
                "episode",
                "--id",
                "10",
                "--language",
                "en",
                "--path",
                "/tv/ep.en.srt",
                "--quality-min-score",
                "1.5",
            ],
        )
        .await;
    assert!(run.usage_error().starts_with(
        "error: invalid quality_min_score: must be between 0.0 and 1.0, got 1.5\n\n\
         Usage: bazarr subtitles sync "
    ));
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_apply_mod_type_episode_sends_mod_as_action() {
    let expected = request_of(async |c| {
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
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "apply-mod",
            "--yes",
            "remove_HI",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "en",
            "--path",
            "/tv/ep.en.srt",
        ],
        &json!({"operation": "apply_subtitles_mod", "episodeIds": [10], "count": 1, "queued": false}), "Done apply_subtitles_mod for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_apply_mod_refuses_other_subtitle_actions_without_a_request() {
    for action in ["translate", "sync", "extract"] {
        let bazarr = MemoryBazarr::new();
        let run = bazarr
            .run(
                "table",
                &[
                    "subtitles",
                    "apply-mod",
                    "--yes",
                    action,
                    "--type",
                    "movie",
                    "--id",
                    "3",
                    "--language",
                    "en",
                    "--path",
                    "/movies/Arrival.en.srt",
                ],
            )
            .await;
        let expected = format!(
            "error: invalid value '{action}' for '<MOD_NAME>': invalid mod_name: \
             unknown mod `{action}` (expected one of: remove_HI, "
        );
        assert!(run.usage_error().starts_with(&expected), "{}", run.stderr);
        bazarr.assert_no_request();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_apply_mod_type_movie_sends_movie() {
    let expected = request_of(async |c| {
        c.subtitles()
            .apply_mod(
                MediaRef::Movie(MovieId::new(3).unwrap()),
                &SubtitleModOptions {
                    mod_name: "OCR_fixes".parse().unwrap(),
                    language: "en".to_owned(),
                    path: "/movies/Arrival.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "apply-mod",
            "--yes",
            "OCR_fixes",
            "--type",
            "movie",
            "--id",
            "3",
            "--language",
            "en",
            "--path",
            "/movies/Arrival.en.srt",
        ],
        &json!({"operation": "apply_subtitles_mod", "movieIds": [3], "count": 1, "queued": false}),
        "Done apply_subtitles_mod for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_tracks_prints_unified_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles",
        Canned::ok(fixtures::SUBTITLES_TRACKS),
    );
    let table = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "tracks",
                "list",
                "--subtitles-path",
                "/tv/ep.en.srt",
                "--episode-id",
                "10",
            ],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Type", "Stream", "Name", "Language", "Forced", "HI", "Path"]),
            cells(&["Audio", "a:0", "Surround", "English", "", "", ""]),
            cells(&["Embedded", "s:0", "SDH", "English", "No", "Yes", ""]),
            cells(&[
                "External",
                "",
                "ep.es.srt",
                "Spanish",
                "No",
                "No",
                "/tv/ep.es.srt"
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.subtitles()
                .tracks(
                    "/tv/ep.en.srt",
                    Some(MediaRef::Episode(EpisodeId::new(10).unwrap())),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_tracks_with_both_ids_sends_no_request() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "tracks",
                "list",
                "--subtitles-path",
                "/tv/ep.en.srt",
                "--episode-id",
                "10",
                "--movie-id",
                "3",
            ],
        )
        .await;
    assert!(run.usage_error().starts_with(
        "error: give at most one of --episode-id and --movie-id\n\n\
         Usage: bazarr subtitles tracks list "
    ));
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_tracks_prints_empty_message_for_movie() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles",
        Canned::json(&json!({"data": {
            "audio_tracks": [],
            "embedded_subtitles_tracks": [],
            "external_subtitles_tracks": []
        }})),
    );
    bazarr
        .run(
            "table",
            &[
                "subtitles",
                "tracks",
                "list",
                "--subtitles-path",
                "/movies/Arrival.en.srt",
                "--movie-id",
                "3",
            ],
        )
        .await
        .assert_line("No tracks found.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.subtitles()
                .tracks(
                    "/movies/Arrival.en.srt",
                    Some(MediaRef::Movie(MovieId::new(3).unwrap())),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_tracks_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles",
        Canned::ok(fixtures::SUBTITLES_TRACKS),
    );
    let parsed = bazarr
        .run(
            "json",
            &[
                "subtitles",
                "tracks",
                "list",
                "--subtitles-path",
                "/tv/ep.en.srt",
            ],
        )
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SUBTITLES_TRACKS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.subtitles().tracks("/tv/ep.en.srt", None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_guess_info_repeats_filenames_and_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/info",
        Canned::ok(fixtures::SUBTITLES_INFO),
    );
    let table = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "guess-info",
                "--filename",
                "Show.S01E02.en.srt",
                "--filename",
                "Movie.2016.es.srt",
            ],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Filename", "Language", "Season", "Episode"]),
            cells(&["Show.S01E02.en.srt", "English", "1", "2"]),
            cells(&["Movie.2016.es.srt", "Spanish", "0", "0"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.subtitles()
                .info(["Show.S01E02.en.srt", "Movie.2016.es.srt"])
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_guess_info_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/info",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["subtitles", "guess-info", "--filename", "x.srt"])
        .await
        .assert_line("No results.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.subtitles().info(["x.srt"]).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_guess_info_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/info",
        Canned::ok(fixtures::SUBTITLES_INFO),
    );
    let parsed = bazarr
        .run(
            "json",
            &[
                "subtitles",
                "guess-info",
                "--filename",
                "Show.S01E02.en.srt",
                "--filename",
                "Movie.2016.es.srt",
            ],
        )
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SUBTITLES_INFO)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.subtitles()
                .info(["Show.S01E02.en.srt", "Movie.2016.es.srt"])
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_cues_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/contents",
        Canned::ok(fixtures::SUBTITLES_CONTENTS),
    );
    let table = bazarr
        .run(
            "table",
            &["subtitles", "cues", "list", "--path", "/tv/ep.en.srt"],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["#", "Start", "End", "Text"]),
            cells(&["1", "00:00:01.000", "00:00:03.500", "Hello"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.subtitles().contents("/tv/ep.en.srt").await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_cues_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/contents",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run(
            "table",
            &["subtitles", "cues", "list", "--path", "/tv/ep.en.srt"],
        )
        .await
        .assert_line("No cues.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.subtitles().contents("/tv/ep.en.srt").await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_cues_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/contents",
        Canned::ok(fixtures::SUBTITLES_CONTENTS),
    );
    let parsed = bazarr
        .run(
            "json",
            &["subtitles", "cues", "list", "--path", "/tv/ep.en.srt"],
        )
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SUBTITLES_CONTENTS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.subtitles().contents("/tv/ep.en.srt").await }).await
    );
}

/// The MCP tool reads cues in windows of at most 1000; the CLI prints the
/// whole file.
#[tokio::test(flavor = "multi_thread")]
async fn subtitles_list_cues_prints_every_cue_of_a_long_file() {
    let cues: Vec<_> = (1..=1001)
        .map(|index| json!({"index": index, "content": format!("Line {index}")}))
        .collect();
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/subtitles/contents",
        Canned::json(&json!({ "data": cues })),
    );
    let parsed = bazarr
        .run(
            "json",
            &["subtitles", "cues", "list", "--path", "/tv/ep.en.srt"],
        )
        .await
        .json();
    assert_eq!(parsed.as_array().map(Vec::len), Some(1001));
    assert_eq!(parsed[1000]["content"], "Line 1001");
}
