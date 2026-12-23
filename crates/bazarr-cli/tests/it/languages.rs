//! `bazarr languages list` against a mock Bazarr: the request it sends and
//! what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};

use crate::common::{MemoryBazarr, cells, fixture_json};
use serde_json::json;

#[tokio::test(flavor = "multi_thread")]
async fn languages_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages",
        Canned::ok(fixtures::SYSTEM_LANGUAGES),
    );
    let table = bazarr.run("table", &["languages", "list"]).await.table();
    assert_eq!(
        table,
        [
            cells(&["Name", "Code2", "Code3", "Enabled"]),
            cells(&["English", "en", "eng", "Yes"]),
            cells(&["Spanish", "es", "spa", "No"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn languages_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages",
        Canned::json(&json!([])),
    );
    bazarr
        .run("table", &["languages", "list"])
        .await
        .assert_line("No languages configured.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn languages_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages",
        Canned::ok(fixtures::SYSTEM_LANGUAGES),
    );
    let parsed = bazarr.run("json", &["languages", "list"]).await.json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_LANGUAGES));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn languages_list_prints_csv() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages",
        Canned::ok(fixtures::SYSTEM_LANGUAGES),
    );
    let run = bazarr.run("csv", &["languages", "list"]).await;
    assert_eq!(
        run.success(),
        "Name,Code2,Code3,Enabled\nEnglish,en,eng,Yes\nSpanish,es,spa,No\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().list().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn languages_list_history_sends_history_and_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages",
        Canned::ok(fixtures::SYSTEM_LANGUAGES_HISTORY),
    );
    let table = bazarr
        .run("table", &["languages", "list", "--history"])
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Name", "Code2", "Code3", "Enabled"]),
            cells(&["English", "en", "eng", "No"]),
            cells(&["French", "fr", "fra", "No"]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().in_history().await }).await
    );
}
