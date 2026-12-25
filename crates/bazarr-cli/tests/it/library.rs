//! `bazarr library search` and its `bazarr search` shortcut against a mock
//! Bazarr: the request each sends and what it prints. Also what the paged
//! lists of the library print without rows.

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

/// Runs `args` in table mode against a `route` that answers no rows of
/// `total` and returns what it prints.
async fn print_without_rows(route: &'static str, total: u32, args: &[&str]) -> String {
    let empty = Canned::json(&json!({"data": [], "total": total}));
    let bazarr = MemoryBazarr::with_response(Method::GET, route, empty);
    bazarr.run("table", args).await.success().to_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_filter_that_matches_nothing_does_not_claim_the_list_is_empty() {
    for (route, args) in [
        ("/api/series", &["series", "list", "--series-id", "5"][..]),
        ("/api/series", &["series", "list", "--profile", "none"]),
        ("/api/movies", &["movies", "list", "--movie-id", "5"]),
        ("/api/movies", &["movies", "list", "--unmonitored"]),
        ("/api/movies", &["movies", "list", "--profile", "2"]),
        ("/api/movies", &["movies", "list", "--missing"]),
        (
            "/api/movies",
            &["movies", "list", "--audio-language", "English"],
        ),
        ("/api/movies", &["movies", "list", "--tag", "kids"]),
        (
            "/api/episodes/wanted",
            &["episodes", "wanted", "list", "--episode-id", "5"],
        ),
        (
            "/api/movies/wanted",
            &["movies", "wanted", "list", "--movie-id", "5"],
        ),
        (
            "/api/episodes/history",
            &["episodes", "history", "list", "--episode-id", "5"],
        ),
        (
            "/api/movies/history",
            &["movies", "history", "list", "--movie-id", "5"],
        ),
    ] {
        assert_eq!(
            print_without_rows(route, 0, args).await,
            "Nothing matches the filters.\n",
            "{args:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_past_the_end_names_the_last_page() {
    let args = ["movies", "list", "--page", "9", "--page-size", "25"];
    assert_eq!(
        print_without_rows("/api/movies", 60, &args).await,
        "Page 9 is past the end; the last page is 3 (60 records).\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn sorting_an_empty_library_is_not_a_filter() {
    let args = ["movies", "list", "--sort", "year", "--desc", "--page", "2"];
    assert_eq!(
        print_without_rows("/api/movies", 0, &args).await,
        "No movies in the library.\n"
    );
}
