//! `bazarr movies ...` (except `blacklist` and `history`) against a mock
//! Bazarr: the request each command sends and what it prints.

use bazarr_core::Method;
use bazarr_core::models::TargetedAction;

use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::LibraryKind, models::LibraryQuery, models::LibraryRef, models::MediaRef,
    models::MediaTarget, models::MovieId, models::MovieSort, models::Paging, models::ProfileFilter,
    models::ProfileId, models::ProviderGrabOptions, models::ProviderSubtitle, models::SortOrder,
    models::SubtitleDeleteOptions, models::SubtitleFlags, models::SubtitleUpload,
};

use crate::common::{
    FIRST_PAGE, MemoryBazarr, SubtitleFile, assert_multipart_file, assert_write, cells,
    fixture_json,
};
use serde_json::json;

const HEADERS: [&str; 7] = [
    "ID",
    "Title",
    "Year",
    "Subs",
    "Missing",
    "Profile",
    "Monitored",
];

fn movie_rows() -> [Vec<String>; 2] {
    [
        cells(&HEADERS),
        cells(&["7", "Arrival", "2016", "en", "", "", "Yes"]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies",
        Canned::ok(fixtures::MOVIES_PAGE),
    );
    let run = bazarr.run("table", &["movies", "list"]).await;
    assert_eq!(run.table(), movie_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (1 record)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_paging_sends_start_and_length_and_offsets_footer() {
    let mut page: serde_json::Value = serde_json::from_str(fixtures::MOVIES_PAGE).unwrap();
    page["total"] = json!(58);
    let bazarr = MemoryBazarr::with_response(Method::GET, "/api/movies", Canned::json(&page));
    let run = bazarr
        .run(
            "table",
            &["movies", "list", "--page", "11", "--page-size", "2"],
        )
        .await;
    assert_eq!(run.table(), movie_rows());
    assert_eq!(run.text_lines(), ["Page 11 of 29 (58 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: Paging {
                        start: Some(20),
                        length: Some(2),
                    },
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_id_filter_passes_movie_ids_and_prints_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies",
        Canned::ok(fixtures::MOVIES_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &["movies", "list", "--movie-id", "3", "--movie-id", "4"],
        )
        .await;
    assert_eq!(run.table(), movie_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (1 record)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ids: vec![MovieId::new(3).unwrap(), MovieId::new(4).unwrap()],
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_passes_every_filter_and_prints_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies",
        Canned::ok(fixtures::MOVIES_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "movies",
                "list",
                "--tag",
                "4k",
                "--tag",
                "anime",
                "--audio-language",
                "English",
                "--missing",
                "--profile",
                "3",
                "--unmonitored",
                "--desc",
                "--sort",
                "audio-language",
                "--movie-id",
                "3",
                "--page-size",
                "25",
            ],
        )
        .await;
    assert_eq!(run.table(), movie_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (1 record)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: Paging {
                        start: Some(0),
                        length: Some(25),
                    },
                    ids: vec![MovieId::new(3).unwrap()],
                    sort_by: Some(MovieSort::AudioLanguage),
                    sort_order: Some(SortOrder::Desc),
                    monitored: Some(false),
                    missing: Some(true),
                    profile: Some(ProfileFilter::Id(ProfileId::new(3).unwrap())),
                    audio_language: Some("English".to_owned()),
                    tags: vec!["4k".to_owned(), "anime".to_owned()],
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_tags_list_prints_tag_table() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/movies/tags", Canned::ok(fixtures::TAGS));
    let run = bazarr.run("table", &["movies", "tags", "list"]).await;
    assert_eq!(
        run.table(),
        [cells(&["Tag"]), cells(&["4k"]), cells(&["anime"])]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.library().tags(LibraryKind::Movie).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_tags_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/tags",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["movies", "tags", "list"])
        .await
        .assert_line("No movie tags.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.library().tags(LibraryKind::Movie).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_prints_empty_message_without_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["movies", "list"])
        .await
        .assert_line("No movies in the library.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_prints_json_page() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies",
        Canned::ok(fixtures::MOVIES_PAGE),
    );
    let parsed = bazarr.run("json", &["movies", "list"]).await.json();
    assert_eq!(parsed["total"], 1);
    assert_eq!(parsed["data"][0]["radarrId"], 7);
    assert_eq!(parsed["data"][0]["title"], "Arrival");
    assert_eq!(
        parsed["data"][0]["subtitles"][0]["path"],
        "/movies/arrival.en.srt"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_search_subtitles_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/movies",
        Canned::ok(fixtures::PROVIDERS_SEARCH_MOVIE),
    );
    let table = bazarr
        .run("table", &["movies", "subtitles", "search", "3"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&[
                "Score", "Provider", "Lang", "HI", "Forced", "Uploader", "Release", "Subtitle",
            ]),
            cells(&[
                "98",
                "opensubtitles",
                "English",
                "False",
                "False",
                "someone",
                "Arrival.2016.1080p",
                "gASVLQAAAA==opaque-blob",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Movie(MovieId::new(3).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_search_subtitles_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/movies",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["movies", "subtitles", "search", "3"])
        .await
        .assert_line("No provider results.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Movie(MovieId::new(3).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_search_subtitles_prints_json_with_full_subtitle_id() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers/movies",
        Canned::ok(fixtures::PROVIDERS_SEARCH_MOVIE),
    );
    let parsed = bazarr
        .run("json", &["movies", "subtitles", "search", "3"])
        .await
        .json();
    assert_eq!(
        parsed,
        fixture_json(fixtures::PROVIDERS_SEARCH_MOVIE)["data"]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.providers()
                .search(MediaRef::Movie(MovieId::new(3).unwrap()))
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_grab_subtitles_sends_false_flags_by_default() {
    let expected = request_of(async |c| {
        c.providers()
            .grab(
                MediaTarget::Movie(MovieId::new(3).unwrap()),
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
    .await;
    assert_write(
        expected,
        &[
            "movies",
            "subtitles",
            "grab",
            "3",
            "--provider",
            "opensubtitles",
            "--subtitle",
            "gASVLQAAAA==opaque-blob",
        ],
        &json!({"operation": "grab_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        "Done grab_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_download_subtitles_sends_forced_and_hi() {
    let expected = request_of(async |c| {
        c.subtitles()
            .download(
                MediaTarget::Movie(MovieId::new(3).unwrap()),
                "fr",
                SubtitleFlags {
                    forced: true,
                    hi: true,
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "movies",
            "subtitles",
            "download",
            "3",
            "--language",
            "fr",
            "--forced",
            "--hi",
        ],
        &json!({"operation": "download_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        "Done download_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_delete_subtitles_sends_path() {
    let expected = request_of(async |c| {
        c.subtitles()
            .delete(
                MediaTarget::Movie(MovieId::new(3).unwrap()),
                &SubtitleDeleteOptions {
                    language: "en".to_owned(),
                    flags: SubtitleFlags {
                        forced: false,
                        hi: false,
                    },
                    path: "/movies/Arrival.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "movies",
            "subtitles",
            "delete",
            "--yes",
            "3",
            "--language",
            "en",
            "--path",
            "/movies/Arrival.en.srt",
        ],
        &json!({"operation": "delete_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        "Done delete_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_upload_subtitles_sends_flags_and_multipart_file() {
    let contents = "1\n00:00:01,000 --> 00:00:02,000\nHello\n";
    let file = SubtitleFile::new("Arrival.en.srt", contents);
    let expected = request_of(async |c| {
        c.subtitles()
            .upload(
                MediaTarget::Movie(MovieId::new(3).unwrap()),
                "en",
                SubtitleFlags {
                    forced: true,
                    hi: true,
                },
                SubtitleUpload::from_path(file.path()).unwrap(),
            )
            .await
    })
    .await;
    let request = assert_write(
        expected,
        &[
            "movies",
            "subtitles",
            "upload",
            "3",
            "--language",
            "en",
            "--file",
            file.path().to_str().unwrap(),
            "--forced",
            "--hi",
        ],
        &json!({"operation": "upload_subtitles", "movieIds": [3], "count": 1, "queued": false}),
        "Done upload_subtitles for movie 3",
    )
    .await;
    assert_multipart_file(&request, "Arrival.en.srt", contents);
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_scan_disk_patches_action() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Movie(MovieId::new(3).unwrap()),
                TargetedAction::ScanDisk,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "scan-disk", "3"],
        &json!({"operation": "scan_disk", "movieIds": [3], "count": 1, "queued": false}),
        "Done scan_disk for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_search_missing_patches_action() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Movie(MovieId::new(3).unwrap()),
                TargetedAction::SearchMissing,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "search-missing", "3"],
        &json!({"operation": "search_missing", "movieIds": [3], "count": 1, "queued": false}),
        "Done search_missing for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_sync_patches_action() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Movie(MovieId::new(3).unwrap()),
                TargetedAction::Sync,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "sync", "3"],
        &json!({"operation": "sync_metadata", "movieIds": [3], "count": 1, "queued": false}),
        "Done sync_metadata for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_search_wanted_patches_library_wide_action() {
    let expected = request_of(async |c| c.library().search_wanted(LibraryKind::Movie).await).await;
    assert_write(
        expected,
        &["movies", "search-wanted"],
        &json!({"operation": "search_wanted", "count": 0, "queued": false}),
        "Done search_wanted",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_set_profile_pairs_each_repeated_id_with_the_profile() {
    let expected = request_of(async |c| {
        c.movies()
            .set_profile(
                &const { [MovieId::new(3).unwrap(), MovieId::new(4).unwrap()] },
                Some(ProfileId::new(1).unwrap()),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "set-profile", "3", "4", "--profile-id", "1"],
        &json!({"operation": "set_profile", "movieIds": [3, 4], "count": 2, "queued": false}),
        "Done set_profile for movies 3, 4",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_set_profile_single_id_uses_singular_noun() {
    let expected = request_of(async |c| {
        c.movies()
            .set_profile(
                &const { [MovieId::new(3).unwrap()] },
                Some(ProfileId::new(1).unwrap()),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "set-profile", "3", "--profile-id", "1"],
        &json!({"operation": "set_profile", "movieIds": [3], "count": 1, "queued": false}),
        "Done set_profile for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_clear_profile_sends_null_profile() {
    let expected = request_of(async |c| {
        c.movies()
            .set_profile(&const { [MovieId::new(3).unwrap()] }, None)
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "clear-profile", "--yes", "3"],
        &json!({"operation": "clear_profile", "movieIds": [3], "count": 1, "queued": false}),
        "Done clear_profile for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_wanted_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/wanted",
        Canned::ok(fixtures::MOVIES_WANTED_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "movies",
                "wanted",
                "list",
                "--page",
                "2",
                "--page-size",
                "1",
            ],
        )
        .await;
    assert_eq!(
        run.table(),
        [
            cells(&["ID", "Title", "Missing"]),
            cells(&["7", "Arrival", "de:hi"]),
        ]
    );
    assert_eq!(run.text_lines(), ["Page 2 of 3 (3 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.wanted()
                .movies(
                    Paging {
                        start: Some(1),
                        length: Some(1),
                    },
                    &[],
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_wanted_sends_radarr_id_without_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/wanted",
        Canned::ok(fixtures::MOVIES_WANTED_PAGE),
    );
    let run = bazarr
        .run("table", &["movies", "wanted", "list", "--movie-id", "4"])
        .await;
    assert_eq!(
        run.table(),
        [
            cells(&["ID", "Title", "Missing"]),
            cells(&["7", "Arrival", "de:hi"]),
        ]
    );
    assert_eq!(run.text_lines(), [] as [&str; 0]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.wanted()
                .movies(FIRST_PAGE, &const { [MovieId::new(4).unwrap()] })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_wanted_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/wanted",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["movies", "wanted", "list"])
        .await
        .assert_line("No wanted movies.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().movies(FIRST_PAGE, &[]).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_wanted_prints_json_page() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/wanted",
        Canned::ok(fixtures::MOVIES_WANTED_PAGE),
    );
    let parsed = bazarr
        .run("json", &["movies", "wanted", "list"])
        .await
        .json();
    assert_eq!(parsed["total"], 3);
    assert_eq!(parsed["data"][0]["radarrId"], 7);
    assert_eq!(parsed["data"][0]["missing_subtitles"][0]["code2"], "de");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.wanted().movies(FIRST_PAGE, &[]).await }).await
    );
}
