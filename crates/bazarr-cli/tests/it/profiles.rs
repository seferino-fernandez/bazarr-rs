//! `bazarr profiles list` against a mock Bazarr: the request it sends and
//! what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};

use crate::common::{MemoryBazarr, cells};
use serde_json::json;

#[tokio::test(flavor = "multi_thread")]
async fn profiles_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages/profiles",
        Canned::ok(fixtures::LANGUAGE_PROFILES),
    );
    let table = bazarr.run("table", &["profiles", "list"]).await.table();
    assert_eq!(
        table,
        [
            cells(&["ID", "Name", "Cutoff", "Languages", "Must-Contain", "Tag"]),
            cells(&["1", "English", "", "en", "", ""]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().profiles().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn profiles_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages/profiles",
        Canned::json(&json!([])),
    );
    bazarr
        .run("table", &["profiles", "list"])
        .await
        .assert_line("No language profiles configured.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().profiles().await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn profiles_list_prints_json_with_the_original_format_as_sent() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/languages/profiles",
        Canned::ok(fixtures::LANGUAGE_PROFILES_ORIGINAL_FORMAT_STRING),
    );
    let parsed = bazarr.run("json", &["profiles", "list"]).await.json();
    assert_eq!(parsed[0]["profileId"], 1);
    assert_eq!(parsed[0]["items"][0]["language"], "en");
    assert_eq!(parsed[0]["originalFormat"], "True");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.languages().profiles().await }).await
    );
}
