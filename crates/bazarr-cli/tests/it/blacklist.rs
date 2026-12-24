//! `bazarr episodes blacklist ...` and `bazarr movies blacklist ...` against
//! a mock Bazarr: the request each command sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::BlacklistAddOptions, models::BlacklistSelector, models::EpisodeId, models::MediaKind,
    models::MediaTarget, models::MovieId, models::Paging, models::ProviderSubtitle,
    models::SeriesId,
};

use crate::common::{FIRST_PAGE, MemoryBazarr, assert_write, cells, fixture_json};
use serde_json::json;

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
        request_of(async |c| {
            c.blacklist()
                .episodes(Paging {
                    start: Some(0),
                    length: Some(10),
                })
                .await
        })
        .await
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
async fn episodes_blacklist_add_posts_entry() {
    let expected = request_of(async |c| {
        c.blacklist()
            .add(
                MediaTarget::Episode {
                    series: SeriesId::new(1).unwrap(),
                    episode: EpisodeId::new(42).unwrap(),
                },
                &ProviderSubtitle {
                    provider: "opensubtitles".to_owned(),
                    subs_id: "abc".to_owned(),
                },
                &BlacklistAddOptions {
                    language: "en".to_owned(),
                    subtitles_path: "/tv/bb/s01e01.en.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "episodes",
            "blacklist",
            "add",
            "--yes",
            "--series-id",
            "1",
            "42",
            "--provider",
            "opensubtitles",
            "--subs-id",
            "abc",
            "--language",
            "en",
            "--path",
            "/tv/bb/s01e01.en.srt",
        ],
        &json!({"operation": "add_blacklist", "episodeIds": [42], "count": 1, "queued": false}),
        "Done add_blacklist for episode 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_delete_all_clears_all_entries() {
    let expected = request_of(async |c| {
        c.blacklist()
            .delete(MediaKind::Episode, &BlacklistSelector::All)
            .await
    })
    .await;
    assert_write(
        expected,
        &["episodes", "blacklist", "delete", "--yes", "--all"],
        &json!({"operation": "delete_blacklist", "count": 0, "queued": false}),
        "Done delete_blacklist",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_delete_entry_sends_provider_and_subs_id() {
    let expected = request_of(async |c| {
        c.blacklist()
            .delete(
                MediaKind::Episode,
                &BlacklistSelector::Entry(ProviderSubtitle {
                    provider: "opensubtitles".to_owned(),
                    subs_id: "abc".to_owned(),
                }),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "episodes",
            "blacklist",
            "delete",
            "--yes",
            "--provider",
            "opensubtitles",
            "--subs-id",
            "abc",
        ],
        &json!({"operation": "delete_blacklist", "subtitleIds": ["abc"], "count": 1, "queued": false}), "Done delete_blacklist for subtitle abc",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_delete_without_selector_sends_no_request() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run("table", &["episodes", "blacklist", "delete"])
        .await;
    assert!(run.usage_error().starts_with(
        "error: invalid selector: specify either all, or both a provider and a subtitle id\n\n\
         Usage: bazarr episodes blacklist delete "
    ));
    bazarr.assert_no_request();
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
        request_of(async |c| {
            c.blacklist()
                .movies(Paging {
                    start: Some(0),
                    length: Some(5),
                })
                .await
        })
        .await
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

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_add_posts_entry() {
    let expected = request_of(async |c| {
        c.blacklist()
            .add(
                MediaTarget::Movie(MovieId::new(3).unwrap()),
                &ProviderSubtitle {
                    provider: "subdl".to_owned(),
                    subs_id: "xyz".to_owned(),
                },
                &BlacklistAddOptions {
                    language: "fr".to_owned(),
                    subtitles_path: "/movies/Arrival.fr.forced.srt".to_owned(),
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "movies",
            "blacklist",
            "add",
            "--yes",
            "3",
            "--provider",
            "subdl",
            "--subs-id",
            "xyz",
            "--language",
            "fr",
            "--path",
            "/movies/Arrival.fr.forced.srt",
        ],
        &json!({"operation": "add_blacklist", "movieIds": [3], "count": 1, "queued": false}),
        "Done add_blacklist for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_delete_all_clears_all_entries() {
    let expected = request_of(async |c| {
        c.blacklist()
            .delete(MediaKind::Movie, &BlacklistSelector::All)
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "blacklist", "delete", "--yes", "--all"],
        &json!({"operation": "delete_blacklist", "count": 0, "queued": false}),
        "Done delete_blacklist",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_delete_entry_sends_provider_and_subs_id() {
    let expected = request_of(async |c| {
        c.blacklist()
            .delete(
                MediaKind::Movie,
                &BlacklistSelector::Entry(ProviderSubtitle {
                    provider: "subdl".to_owned(),
                    subs_id: "xyz".to_owned(),
                }),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "movies",
            "blacklist",
            "delete",
            "--yes",
            "--provider",
            "subdl",
            "--subs-id",
            "xyz",
        ],
        &json!({"operation": "delete_blacklist", "subtitleIds": ["xyz"], "count": 1, "queued": false}), "Done delete_blacklist for subtitle xyz",
    )
    .await;
}
