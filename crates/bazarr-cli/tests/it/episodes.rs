//! `bazarr episodes ...` (except `blacklist` and `history`) against a mock
//! Bazarr: the request each command sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::EpisodeId, models::EpisodeSelector, models::MediaRef, models::MediaTarget,
    models::Paging, models::ProviderGrabOptions, models::ProviderSubtitle, models::SeriesId,
    models::SubtitleDeleteOptions, models::SubtitleFlags, models::SubtitleUpload,
};

use crate::common::{
    FIRST_PAGE, MemoryBazarr, SubtitleFile, assert_multipart_file, assert_write, cells,
    fixture_json,
};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_prints_table() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/episodes", Canned::ok(fixtures::EPISODES));
    let table = bazarr
        .run("table", &["episodes", "list", "--series-id", "1"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["ID", "Episode", "Title", "Subs", "Missing", "Monitored"]),
            cells(&[
                "10",
                "S01E02",
                "Cat's in the Bag...",
                "en, es",
                "fr:hi",
                "Yes"
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.episodes()
                .list(&EpisodeSelector::series(vec![SeriesId::new(1).unwrap()]).unwrap())
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_repeats_series_ids() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/episodes", Canned::ok(fixtures::EPISODES));
    bazarr
        .run(
            "table",
            &["episodes", "list", "--series-id", "1", "--series-id", "2"],
        )
        .await
        .success();
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.episodes()
                .list(
                    &EpisodeSelector::series(vec![
                        SeriesId::new(1).unwrap(),
                        SeriesId::new(2).unwrap(),
                    ])
                    .unwrap(),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_takes_one_kind_of_id() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &["episodes", "list", "--series-id", "1", "--episode-id", "99"],
        )
        .await;
    assert!(run.usage_error().starts_with(
        "error: the argument '--series-id <SERIES_ID>' cannot be used with \
         '--episode-id <EPISODE_ID>'\n"
    ));
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["episodes", "list", "--episode-id", "99"])
        .await
        .assert_line("No episodes found.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.episodes()
                .list(&EpisodeSelector::episodes(vec![EpisodeId::new(99).unwrap()]).unwrap())
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_prints_json() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/episodes", Canned::ok(fixtures::EPISODES));
    let parsed = bazarr
        .run("json", &["episodes", "list", "--series-id", "1"])
        .await
        .json();
    assert_eq!(parsed[0]["sonarrEpisodeId"], 10);
    assert_eq!(parsed[0]["title"], "Cat's in the Bag...");
    assert_eq!(parsed[0]["subtitles"][0]["path"], "/tv/ep.en.srt");
    assert_eq!(parsed[0]["subtitles"][1]["embedded_track_id"], 3);
    assert_eq!(parsed[0]["missing_subtitles"][0]["hi"], true);
    assert_eq!(parsed.as_array().map(Vec::len), Some(1));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.episodes()
                .list(&EpisodeSelector::series(vec![SeriesId::new(1).unwrap()]).unwrap())
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_search_subtitles_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/episodes",
        Canned::ok(fixtures::PROVIDERS_SEARCH_EPISODE),
    );
    let table = bazarr
        .run("table", &["episodes", "subtitles", "search", "10"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&[
                "Score", "Provider", "Lang", "HI", "Forced", "Uploader", "Release", "Subtitle",
            ]),
            cells(&[
                "120",
                "opensubtitles",
                "English",
                "False",
                "False",
                "someone",
                "Breaking.Bad.S01E02.1080p",
                "gASVLQAAAA==opaque-blob",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Episode(EpisodeId::new(10).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_search_subtitles_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/episodes",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["episodes", "subtitles", "search", "10"])
        .await
        .assert_line("No provider results.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Episode(EpisodeId::new(10).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_search_subtitles_prints_json_with_full_subtitle_id() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/episodes",
        Canned::ok(fixtures::PROVIDERS_SEARCH_EPISODE),
    );
    let parsed = bazarr
        .run("json", &["episodes", "subtitles", "search", "10"])
        .await
        .json();
    assert_eq!(
        parsed,
        fixture_json(fixtures::PROVIDERS_SEARCH_EPISODE)["data"]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Episode(EpisodeId::new(10).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_grab_subtitles_sends_true_flags() {
    let expected = request_of(async |c| {
        c.providers()
            .grab(
                MediaTarget::Episode {
                    series: SeriesId::new(1).unwrap(),
                    episode: EpisodeId::new(10).unwrap(),
                },
                &ProviderSubtitle {
                    provider: "podnapisi".to_owned(),
                    subs_id: "gASVLQAAAA==episode-blob".to_owned(),
                },
                &ProviderGrabOptions {
                    flags: SubtitleFlags {
                        forced: true,
                        hi: true,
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
            "episodes",
            "subtitles",
            "grab",
            "--series-id",
            "1",
            "10",
            "--provider",
            "podnapisi",
            "--subtitle",
            "gASVLQAAAA==episode-blob",
            "--hi",
            "--forced",
            "--original-format",
        ],
        &json!({"operation": "grab_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued grab_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_download_subtitles_sends_false_flags_by_default() {
    let expected = request_of(async |c| {
        c.subtitles()
            .download(
                MediaTarget::Episode {
                    series: SeriesId::new(1).unwrap(),
                    episode: EpisodeId::new(10).unwrap(),
                },
                "fr",
                SubtitleFlags {
                    forced: false,
                    hi: false,
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "episodes",
            "subtitles",
            "download",
            "--series-id",
            "1",
            "10",
            "--language",
            "fr",
        ],
        &json!({"operation": "download_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued download_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_download_subtitles_surfaces_plain_text_upstream_error() {
    let bazarr = MemoryBazarr::with_response(
        Method::PATCH,
        "/api/episodes/subtitles",
        Canned::status(500.try_into().unwrap(), "no provider found"),
    );
    let run = bazarr
        .run(
            "json",
            &[
                "episodes",
                "subtitles",
                "download",
                "--series-id",
                "1",
                "10",
                "--language",
                "fr",
            ],
        )
        .await;
    assert_eq!(
        run.failure(),
        "bazarr: Bazarr rejected the request (HTTP 500): no provider found\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.subtitles()
                .download(
                    MediaTarget::Episode {
                        series: SeriesId::new(1).unwrap(),
                        episode: EpisodeId::new(10).unwrap(),
                    },
                    "fr",
                    SubtitleFlags {
                        forced: false,
                        hi: false,
                    },
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_delete_subtitles_sends_hi_and_path() {
    let expected = request_of(async |c| {
        c.subtitles()
            .delete(
                MediaTarget::Episode {
                    series: SeriesId::new(1).unwrap(),
                    episode: EpisodeId::new(10).unwrap(),
                },
                &SubtitleDeleteOptions {
                    language: "en".to_owned(),
                    flags: SubtitleFlags {
                        forced: false,
                        hi: true,
                    },
                    path: "/tv/ep.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "episodes",
            "subtitles",
            "delete",
            "--yes",
            "--series-id",
            "1",
            "10",
            "--language",
            "en",
            "--path",
            "/tv/ep.en.srt",
            "--hi",
        ],
        &json!({"operation": "delete_subtitles", "episodeIds": [10], "count": 1, "queued": false}),
        "Done delete_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_upload_subtitles_sends_flags_and_multipart_file() {
    let contents = "1\n00:00:01,000 --> 00:00:02,000\nSay my name.\n";
    let file = SubtitleFile::new("Show.S01E02.en.srt", contents);
    let expected = request_of(async |c| {
        c.subtitles()
            .upload(
                MediaTarget::Episode {
                    series: SeriesId::new(1).unwrap(),
                    episode: EpisodeId::new(10).unwrap(),
                },
                "en",
                SubtitleFlags {
                    forced: false,
                    hi: false,
                },
                SubtitleUpload::from_path(file.path()).unwrap(),
            )
            .await
    })
    .await;
    let request = assert_write(
        expected,
        &[
            "episodes",
            "subtitles",
            "upload",
            "10",
            "--series-id",
            "1",
            "--language",
            "en",
            "--file",
            file.path().to_str().unwrap(),
        ],
        &json!({"operation": "upload_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
        "Queued upload_subtitles for episode 10",
    )
    .await;
    assert_multipart_file(&request, "Show.S01E02.en.srt", contents);
}

#[tokio::test(flavor = "multi_thread")]
async fn uploading_a_missing_file_is_a_usage_error() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "subtitles",
                "upload",
                "10",
                "--series-id",
                "1",
                "--language",
                "en",
                "--file",
                "no-such-file.srt",
            ],
        )
        .await;
    assert_eq!(
        run.usage_error(),
        "bazarr: invalid path: subtitle file no-such-file.srt could not be read: \
         entity not found\n"
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_wanted_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/wanted",
        Canned::ok(fixtures::EPISODES_WANTED_PAGE),
    );
    let run = bazarr.run("table", &["episodes", "wanted", "list"]).await;
    assert_eq!(
        run.table(),
        [
            cells(&["Series", "Episode", "Title", "Missing", "Episode ID"]),
            cells(&["Breaking Bad", "1x02", "Cat's in the Bag...", "fr", "10"]),
        ]
    );
    assert_eq!(run.text_lines(), ["Page 1 of 1 (12 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().episodes(FIRST_PAGE, &[]).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_wanted_sends_start_and_length() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/wanted",
        Canned::ok(fixtures::EPISODES_WANTED_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "wanted",
                "list",
                "--page",
                "1",
                "--page-size",
                "5",
            ],
        )
        .await;
    assert_eq!(run.text_lines(), ["Page 1 of 3 (12 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().episodes(Paging::window(0, 5), &[],).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_wanted_sends_episode_ids() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/wanted",
        Canned::ok(fixtures::EPISODES_WANTED_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "wanted",
                "list",
                "--episode-id",
                "10",
                "--episode-id",
                "11",
            ],
        )
        .await;
    assert_eq!(
        run.table(),
        [
            cells(&["Series", "Episode", "Title", "Missing", "Episode ID"]),
            cells(&["Breaking Bad", "1x02", "Cat's in the Bag...", "fr", "10"]),
        ]
    );
    // The fixture's one row is every match; its `total` of 12 is not used.
    assert_eq!(run.text_lines(), ["Page 1 of 1 (1 record)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.wanted()
                .episodes(
                    FIRST_PAGE,
                    &const { [EpisodeId::new(10).unwrap(), EpisodeId::new(11).unwrap()] },
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wanted_list_filtered_by_id_returns_every_match() {
    for (route, id, args) in [
        (
            "/api/episodes/wanted",
            "sonarrEpisodeId",
            ["episodes", "wanted", "list", "--episode-id", "10"],
        ),
        (
            "/api/movies/wanted",
            "radarrId",
            ["movies", "wanted", "list", "--movie-id", "10"],
        ),
    ] {
        let rows: Vec<Value> = (1..=60).map(|n| json!({ id: n })).collect();
        let reply = json!({ "data": rows, "total": 60 });
        let bazarr = MemoryBazarr::with_response(Method::GET, route, Canned::json(&reply));
        let printed = bazarr.run("json", &args).await.json();
        assert_eq!(printed["data"], reply["data"], "{args:?}");
        assert_eq!(printed["total"], 60, "{args:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_wanted_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/wanted",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["episodes", "wanted", "list"])
        .await
        .assert_line("No wanted episodes.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().episodes(FIRST_PAGE, &[]).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_wanted_prints_json_page() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/wanted",
        Canned::ok(fixtures::EPISODES_WANTED_PAGE),
    );
    let parsed = bazarr
        .run("json", &["episodes", "wanted", "list"])
        .await
        .json();
    assert_eq!(parsed["total"], 12);
    assert_eq!(parsed["data"][0]["sonarrEpisodeId"], 10);
    assert_eq!(parsed["data"][0]["seriesTitle"], "Breaking Bad");
    assert_eq!(parsed["data"][0]["episode_number"], "1x02");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().episodes(FIRST_PAGE, &[]).await }).await
    );
}
