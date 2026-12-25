//! `bazarr series ...` against a mock Bazarr: the request each command sends
//! and what it prints.

use bazarr_core::Method;
use bazarr_core::models::TargetedAction;

use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::LibraryKind, models::LibraryQuery, models::LibraryRef, models::Paging,
    models::ProfileFilter, models::ProfileId, models::SeriesId, models::SeriesSort,
    models::SortOrder,
};

use crate::common::{FIRST_PAGE, MemoryBazarr, assert_write, cells};
use serde_json::json;

const HEADERS: [&str; 7] = [
    "ID",
    "Title",
    "Year",
    "Files",
    "Missing",
    "Profile",
    "Monitored",
];

fn series_rows() -> [Vec<String>; 2] {
    [
        cells(&HEADERS),
        cells(&["1", "Breaking Bad", "2008", "62", "3", "4", "Yes"]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let run = bazarr.run("table", &["series", "list"]).await;
    assert_eq!(run.table(), series_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 3 (137 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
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
async fn series_list_page_two_of_ten_sends_start_ten_and_length_ten() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &["series", "list", "--page", "2", "--page-size", "10"],
        )
        .await;
    assert_eq!(run.table(), series_rows());
    assert_eq!(run.text_lines(), ["Page 2 of 14 (137 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: Paging {
                        start: Some(10),
                        length: Some(10),
                    },
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_page_zero_is_a_usage_error_without_a_request() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let run = bazarr
        .run("table", &["series", "list", "--page", "0"])
        .await;
    assert!(
        run.usage_error()
            .starts_with("error: invalid value '0' for '--page <PAGE>': 0 is not in 1..")
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_page_size_past_one_thousand_is_a_usage_error() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let run = bazarr
        .run("table", &["series", "list", "--page-size", "1001"])
        .await;
    assert!(run.usage_error().starts_with(
        "error: invalid value '1001' for '--page-size <PAGE_SIZE>': 1001 is not in 1..=1000"
    ));
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_id_filter_passes_series_ids_and_prints_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE_FILTERED),
    );
    let run = bazarr
        .run(
            "table",
            &["series", "list", "--series-id", "1", "--series-id", "2"],
        )
        .await;
    assert_eq!(run.table(), series_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (2 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ids: vec![SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()],
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_single_id_filter_still_prints_footer() {
    let mut page: serde_json::Value = serde_json::from_str(fixtures::SERIES_PAGE_FILTERED).unwrap();
    page["total"] = json!(1);
    let bazarr = MemoryBazarr::with_response(Method::GET, "/api/series", Canned::json(&page));
    let run = bazarr
        .run("table", &["series", "list", "--series-id", "1"])
        .await;
    assert_eq!(run.table(), series_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (1 record)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ids: vec![SeriesId::new(1).unwrap()],
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_sends_sort_desc_tag_and_no_profile_and_prints_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE_FILTERED),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "series",
                "list",
                "--sort",
                "year",
                "--desc",
                "--tag",
                "4k",
                "--profile",
                "none",
            ],
        )
        .await;
    assert_eq!(run.table(), series_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (2 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    sort_by: Some(SeriesSort::Year),
                    sort_order: Some(SortOrder::Desc),
                    profile: Some(ProfileFilter::NoProfile),
                    tags: vec!["4k".to_owned()],
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_sends_monitored_missing_and_audio_language() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE_FILTERED),
    );
    bazarr
        .run(
            "table",
            &[
                "series",
                "list",
                "--monitored",
                "--missing",
                "--audio-language",
                "English",
                "--sort",
                "episode-missing-count",
            ],
        )
        .await
        .success();
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    sort_by: Some(SeriesSort::EpisodeMissingCount),
                    monitored: Some(true),
                    missing: Some(true),
                    audio_language: Some("English".to_owned()),
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_tags_list_prints_tag_table() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/series/tags", Canned::ok(fixtures::TAGS));
    let run = bazarr.run("table", &["series", "tags", "list"]).await;
    assert_eq!(
        run.table(),
        [cells(&["Tag"]), cells(&["4k"]), cells(&["anime"])]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.library().tags(LibraryKind::Series).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_tags_list_prints_json_names() {
    let bazarr =
        MemoryBazarr::with_response(Method::GET, "/api/series/tags", Canned::ok(fixtures::TAGS));
    let parsed = bazarr.run("json", &["series", "tags", "list"]).await.json();
    assert_eq!(parsed, json!(["4k", "anime"]));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.library().tags(LibraryKind::Series).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_tags_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series/tags",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["series", "tags", "list"])
        .await
        .assert_line("No series tags.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.library().tags(LibraryKind::Series).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_list_prints_empty_message_without_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["series", "list"])
        .await
        .assert_line("No series in the library.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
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
async fn series_list_prints_json_page() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let parsed = bazarr.run("json", &["series", "list"]).await.json();
    assert_eq!(parsed["total"], 137);
    assert_eq!(parsed["data"][0]["sonarrSeriesId"], 1);
    assert_eq!(parsed["data"][0]["title"], "Breaking Bad");
    assert_eq!(parsed["data"][0]["profileId"], 4);
    assert_eq!(parsed["data"][0]["tags"], json!(["favorite"]));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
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
async fn series_list_prints_csv() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let run = bazarr.run("csv", &["series", "list"]).await;
    assert_eq!(
        run.success(),
        "ID,Title,Year,Files,Missing,Profile,Monitored\n\
         1,Breaking Bad,2008,62,3,4,Yes\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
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
async fn series_scan_disk_takes_the_series_id_positionally() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Series(SeriesId::new(3).unwrap()),
                TargetedAction::ScanDisk,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "scan-disk", "3"],
        &json!({"operation": "scan_disk", "seriesIds": [3], "count": 1, "queued": false}),
        "Done scan_disk for series 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_search_missing_patches_action() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Series(SeriesId::new(5).unwrap()),
                TargetedAction::SearchMissing,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "search-missing", "5"],
        &json!({"operation": "search_missing", "seriesIds": [5], "count": 1, "queued": true}),
        "Queued search_missing for series 5",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_sync_patches_action() {
    let expected = request_of(async |c| {
        c.library()
            .action(
                LibraryRef::Series(SeriesId::new(5).unwrap()),
                TargetedAction::Sync,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "sync", "5"],
        &json!({"operation": "sync_metadata", "seriesIds": [5], "count": 1, "queued": false}),
        "Done sync_metadata for series 5",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_search_wanted_patches_library_wide_action() {
    let expected = request_of(async |c| c.library().search_wanted(LibraryKind::Series).await).await;
    assert_write(
        expected,
        &["series", "search-wanted"],
        &json!({"operation": "search_wanted", "count": 0, "queued": true}),
        "Queued search_wanted",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_set_profile_pairs_each_repeated_id_with_the_profile() {
    let expected = request_of(async |c| {
        c.series()
            .set_profile(
                &const { [SeriesId::new(5).unwrap(), SeriesId::new(6).unwrap()] },
                Some(ProfileId::new(2).unwrap()),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "set-profile", "5", "6", "--profile-id", "2"],
        &json!({"operation": "set_profile", "seriesIds": [5, 6], "count": 2, "queued": false}),
        "Done set_profile for series 5, 6",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_clear_profile_sends_null_profile() {
    let expected = request_of(async |c| {
        c.series()
            .set_profile(
                &const { [SeriesId::new(5).unwrap(), SeriesId::new(6).unwrap()] },
                None,
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "clear-profile", "--yes", "5", "6"],
        &json!({"operation": "clear_profile", "seriesIds": [5, 6], "count": 2, "queued": false}),
        "Done clear_profile for series 5, 6",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_set_profile_surfaces_json_upstream_error() {
    let bazarr = MemoryBazarr::with_response(
        Method::POST,
        "/api/series",
        Canned::status(
            404.try_into().unwrap(),
            (json!({"message": "Languages profile not found"})).to_string(),
        ),
    );
    let run = bazarr
        .run(
            "table",
            &["series", "set-profile", "5", "--profile-id", "9"],
        )
        .await;
    assert_eq!(
        run.failure(),
        "bazarr: Bazarr rejected the request (HTTP 404): Languages profile not found\n\
         bazarr: hint: list the resource to find valid ids\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .set_profile(
                    &const { [SeriesId::new(5).unwrap()] },
                    Some(ProfileId::new(9).unwrap()),
                )
                .await
        })
        .await
    );
}
