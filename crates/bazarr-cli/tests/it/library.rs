//! `bazarr library search` and its `bazarr search` shortcut against a mock
//! Bazarr: the request each sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};

use crate::common::{MemoryBazarr, cells, fixture_json};
use serde_json::json;

const HEADERS: [&str; 4] = ["Type", "Id", "Title", "Year"];

fn search_rows() -> [Vec<String>; 3] {
    [
        cells(&HEADERS),
        cells(&["series", "12", "Breaking Bad", "2008"]),
        cells(&["movie", "7", "El Camino: A Breaking Bad Movie", "2019"]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn library_search_sends_query_and_prints_series_and_movie_rows() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/searches",
        Canned::ok(fixtures::SYSTEM_SEARCH),
    );
    let run = bazarr
        .run("table", &["library", "search", "breaking"])
        .await;
    assert_eq!(run.table(), search_rows());
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().search("breaking").await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn search_shortcut_sends_the_same_request() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/searches",
        Canned::ok(fixtures::SYSTEM_SEARCH),
    );
    let run = bazarr.run("table", &["search", "breaking"]).await;
    assert_eq!(run.table(), search_rows());
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().search("breaking").await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn library_search_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/searches",
        Canned::ok(fixtures::SYSTEM_SEARCH),
    );
    let parsed = bazarr
        .run("json", &["library", "search", "breaking"])
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::SYSTEM_SEARCH));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().search("breaking").await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn library_search_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/searches",
        Canned::json(&json!([])),
    );
    bazarr
        .run("table", &["library", "search", "nothing matches"])
        .await
        .assert_line("No matching series or movies.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.system().search("nothing matches").await }).await
    );
}
