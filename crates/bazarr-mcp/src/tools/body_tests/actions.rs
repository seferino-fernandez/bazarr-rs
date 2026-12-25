//! Body tests for the library action tools: scan-disk, search-missing,
//! sync and the library-wide wanted search, each with both media types.

use serde_json::json;

use bazarr_core::testing::request_of;
use bazarr_core::{
    Method, models::LibraryKind, models::LibraryRef, models::MovieId, models::SeriesId,
    models::TargetedAction,
};

use super::Coverage;
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    ("bazarr_scan_disk", scan_series_disk_calls_the_core_action),
    (
        "bazarr_search_missing",
        search_series_missing_calls_the_core_action,
    ),
    ("bazarr_sync_metadata", sync_series_calls_the_core_action),
    (
        "bazarr_search_wanted",
        search_series_wanted_calls_the_core_search,
    ),
    ("bazarr_scan_disk", scan_movie_disk_calls_the_core_action),
    (
        "bazarr_search_missing",
        search_movie_missing_calls_the_core_action,
    ),
    ("bazarr_sync_metadata", sync_movie_calls_the_core_action),
    (
        "bazarr_search_wanted",
        search_movies_wanted_calls_the_core_search,
    ),
    (
        "bazarr_scan_disk",
        an_action_given_the_other_kinds_id_is_refused_before_any_request,
    ),
    (
        "bazarr_search_missing",
        an_action_without_the_id_of_its_media_type_is_refused_before_any_request,
    ),
];

#[tokio::test]
async fn scan_series_disk_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/series");

    let result = harness
        .call(
            "bazarr_scan_disk",
            json!({"media_type": "series", "series_id": 1}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Series(SeriesId::new(1).unwrap()),
                    TargetedAction::ScanDisk,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "scan_disk", "seriesIds": [1], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn search_series_missing_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/series");

    let result = harness
        .call(
            "bazarr_search_missing",
            json!({"media_type": "series", "series_id": 1}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Series(SeriesId::new(1).unwrap()),
                    TargetedAction::SearchMissing,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "search_missing", "seriesIds": [1], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn sync_series_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/series");

    let result = harness
        .call(
            "bazarr_sync_metadata",
            json!({"media_type": "series", "series_id": 1}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Series(SeriesId::new(1).unwrap()),
                    TargetedAction::Sync,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "sync_metadata", "seriesIds": [1], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn search_series_wanted_calls_the_core_search() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/series");

    let result = harness
        .call("bazarr_search_wanted", json!({"media_type": "series"}))
        .await;

    harness.expect_request(
        request_of(async |c| c.library().search_wanted(LibraryKind::Series).await).await,
    );
    result.assert_receipt(&json!({"operation": "search_wanted", "count": 0, "queued": true}));
}

#[tokio::test]
async fn scan_movie_disk_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies");

    let result = harness
        .call(
            "bazarr_scan_disk",
            json!({"media_type": "movie", "movie_id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Movie(MovieId::new(7).unwrap()),
                    TargetedAction::ScanDisk,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "scan_disk", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn search_movie_missing_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies");

    let result = harness
        .call(
            "bazarr_search_missing",
            json!({"media_type": "movie", "movie_id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Movie(MovieId::new(7).unwrap()),
                    TargetedAction::SearchMissing,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "search_missing", "movieIds": [7], "count": 1, "queued": true}),
    );
}

#[tokio::test]
async fn sync_movie_calls_the_core_action() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies");

    let result = harness
        .call(
            "bazarr_sync_metadata",
            json!({"media_type": "movie", "movie_id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.library()
                .action(
                    LibraryRef::Movie(MovieId::new(7).unwrap()),
                    TargetedAction::Sync,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "sync_metadata", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn search_movies_wanted_calls_the_core_search() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::PATCH, "/api/movies");

    let result = harness
        .call("bazarr_search_wanted", json!({"media_type": "movie"}))
        .await;

    harness.expect_request(
        request_of(async |c| c.library().search_wanted(LibraryKind::Movie).await).await,
    );
    result.assert_receipt(&json!({"operation": "search_wanted", "count": 0, "queued": true}));
}

#[tokio::test]
async fn an_action_given_the_other_kinds_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_scan_disk",
            json!({"media_type": "series", "series_id": 1, "movie_id": 7}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid_arguments: invalid movie_id: media_type series takes no movie_id"
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn an_action_without_the_id_of_its_media_type_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call("bazarr_search_missing", json!({"media_type": "movie"}))
        .await;

    assert_eq!(
        result.error_text(),
        "invalid_arguments: invalid movie_id: media_type movie needs movie_id"
    );
    harness.expect_no_requests();
}
