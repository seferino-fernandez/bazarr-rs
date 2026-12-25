//! `bazarr episodes blacklist list` and `bazarr movies blacklist list` against
//! a mock Bazarr: the request each command sends and what it prints. The gate
//! tests in `confirm` cover `add` and `delete`.

use bazarr_core::Method;
use bazarr_core::models::Paging;
use bazarr_core::testing::{Canned, fixtures, request_of};

use crate::common::{FIRST_PAGE, MemoryBazarr, cells, fixture_json};

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/blacklist",
        Canned::ok(fixtures::EPISODES_BLACKLIST),
    );
    let table = bazarr
        .run(
            "table",
            &[
                "episodes",
                "blacklist",
                "list",
                "--page",
                "1",
                "--page-size",
                "10",
            ],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&[
                "Time", "Series", "Episode", "Provider", "Language", "Subs Id"
            ]),
            cells(&[
                "07/09/26 14:32:01",
                "Breaking Bad",
                "1x01",
                "opensubtitles",
                "en",
                "abc",
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().episodes(Paging::window(0, 10)).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/blacklist",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["episodes", "blacklist", "list"])
        .await
        .assert_line("No blacklisted episode subtitles.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().episodes(FIRST_PAGE).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_blacklist_page_after_the_first_is_past_the_end() {
    for (kind, route) in [
        ("episodes", "/api/episodes/blacklist"),
        ("movies", "/api/movies/blacklist"),
    ] {
        MemoryBazarr::with_response(Method::GET, route, Canned::ok(fixtures::EMPTY_ENVELOPE))
            .run("table", &[kind, "blacklist", "list", "--page", "3"])
            .await
            .assert_line("Page 3 is past the end.");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/blacklist",
        Canned::ok(fixtures::EPISODES_BLACKLIST),
    );
    let parsed = bazarr
        .run("json", &["episodes", "blacklist", "list"])
        .await
        .json();
    assert_eq!(parsed[0]["seriesTitle"], "Breaking Bad");
    assert_eq!(parsed[0]["episodeTitle"], "Pilot");
    assert_eq!(parsed[0]["subs_id"], "abc");
    assert_eq!(parsed[0]["language"]["code2"], "en");
    assert_eq!(parsed.as_array().map(Vec::len), Some(1));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().episodes(FIRST_PAGE).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_list_prints_table() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/blacklist",
        Canned::ok(fixtures::MOVIES_BLACKLIST),
    );
    let table = bazarr
        .run(
            "table",
            &["movies", "blacklist", "list", "--page-size", "5"],
        )
        .await
        .table();
    assert_eq!(
        table,
        [
            cells(&["Time", "Title", "Provider", "Language", "Subs Id"]),
            cells(&[
                "07/09/26 10:00:00",
                "Inception",
                "opensubtitles",
                "es:forced",
                "xyz"
            ]),
        ]
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().movies(Paging::window(0, 5)).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/blacklist",
        Canned::ok(fixtures::EMPTY_ENVELOPE),
    );
    bazarr
        .run("table", &["movies", "blacklist", "list"])
        .await
        .assert_line("No blacklisted movie subtitles.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().movies(FIRST_PAGE).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_list_prints_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/blacklist",
        Canned::ok(fixtures::MOVIES_BLACKLIST),
    );
    let parsed = bazarr
        .run("json", &["movies", "blacklist", "list"])
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::MOVIES_BLACKLIST)["data"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.blacklist().movies(FIRST_PAGE).await }).await
    );
}
