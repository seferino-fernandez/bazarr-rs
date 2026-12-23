//! `bazarr providers ...` against a mock Bazarr: the request each command
//! sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};

use crate::common::{MemoryBazarr, assert_write, cells, fixture_json};
use serde_json::json;

#[tokio::test(flavor = "multi_thread")]
async fn providers_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers",
        Canned::ok(fixtures::PROVIDERS_STATUS),
    );
    let table = bazarr.run("table", &["providers", "list"]).await.table();
    assert_eq!(
        table,
        [
            cells(&["Provider", "Status", "Retry"]),
            cells(&["opensubtitles", "Good", "-"]),
            cells(&["podnapisi", "Throttled", "in 5 minutes"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.providers().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["providers", "list"])
        .await
        .assert_line("No providers configured.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.providers().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers",
        Canned::ok(fixtures::PROVIDERS_STATUS),
    );
    let parsed = bazarr.run("json", &["providers", "list"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::PROVIDERS_STATUS)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.providers().status().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_list_history_sends_history_and_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/providers",
        Canned::ok(fixtures::PROVIDERS_STATUS_HISTORY),
    );
    let table = bazarr
        .run("table", &["providers", "list", "--history"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Provider", "Status", "Retry"]),
            cells(&["opensubtitlescom", "History", "-"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.providers().in_history().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn providers_reset_posts_reset_action() {
    let expected = request_of(async |c| c.providers().reset().await).await;
    assert_write(
        expected,
        &["providers", "reset"],
        &json!({"operation": "reset_providers", "count": 0, "queued": false}),
        "Done reset_providers",
    )
    .await;
}
