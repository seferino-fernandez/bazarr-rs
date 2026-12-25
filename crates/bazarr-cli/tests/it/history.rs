//! `bazarr history stats`, `bazarr episodes history list` and
//! `bazarr movies history list` against a mock Bazarr: the request each
//! command sends and what it prints.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures, request_of};
use bazarr_core::{
    models::HistoryAction, models::HistoryStatsOptions, models::HistoryTimeFrame, models::Paging,
};

use crate::common::{FIRST_PAGE, MemoryBazarr, cells, fixture_json};
use serde_json::{Value, json};

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_prints_both_sections() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::ok(fixtures::HISTORY_STATS),
    );
    let run = bazarr.run("table", &["history", "stats"]).await;
    assert_eq!(
        run.table(),
        [
            cells(&["Date", "Count"]),
            cells(&["2026-07-01", "3"]),
            cells(&["2026-07-02", "0"]),
            cells(&["Date", "Count"]),
            cells(&["2026-07-01", "1"]),
        ]
    );
    assert_eq!(run.text_lines(), ["Series", "", "Movies"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().stats(&HistoryStatsOptions::default()).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_prints_both_empty_messages() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::json(&json!({"series": [], "movies": []})),
    );
    let run = bazarr.run("table", &["history", "stats"]).await;
    assert_eq!(
        run.success(),
        "Series\nNo series history in this window.\n\nMovies\nNo movie history in this window.\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().stats(&HistoryStatsOptions::default()).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_sends_month_only_when_asked() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::ok(fixtures::HISTORY_STATS),
    );
    bazarr
        .run("table", &["history", "stats", "--time-frame", "month"])
        .await
        .success();
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.history()
                .stats(&HistoryStatsOptions {
                    time_frame: Some(HistoryTimeFrame::Month),
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_action_label_becomes_code_with_time_frame() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::ok(fixtures::HISTORY_STATS),
    );
    bazarr
        .run(
            "table",
            &[
                "history",
                "stats",
                "--action",
                "upgrade",
                "--time-frame",
                "week",
            ],
        )
        .await
        .success();
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.history()
                .stats(&HistoryStatsOptions {
                    time_frame: Some(HistoryTimeFrame::Week),
                    action: Some(HistoryAction::Upgrade),
                    ..Default::default()
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_prints_json_and_sends_provider_and_language() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::ok(fixtures::HISTORY_STATS),
    );
    let parsed = bazarr
        .run(
            "json",
            &[
                "history",
                "stats",
                "--time-frame",
                "year",
                "--action",
                "Translated",
                "--provider",
                "opensubtitles",
                "--language",
                "English",
            ],
        )
        .await
        .json();
    assert_eq!(parsed, fixture_json(fixtures::HISTORY_STATS));
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.history()
                .stats(&HistoryStatsOptions {
                    time_frame: Some(HistoryTimeFrame::Year),
                    action: Some(HistoryAction::Translated),
                    provider: Some("opensubtitles".to_owned()),
                    language: Some("English".to_owned()),
                })
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_prints_typed_csv() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/history/stats",
        Canned::ok(fixtures::HISTORY_STATS),
    );
    let run = bazarr.run("csv", &["history", "stats"]).await;
    assert_eq!(
        run.success(),
        "Type,Date,Count\nseries,2026-07-01,3\nseries,2026-07-02,0\nmovies,2026-07-01,1\n"
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().stats(&HistoryStatsOptions::default()).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_unknown_action_label_is_a_usage_error_without_a_request() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run("table", &["history", "stats", "--action", "nope"])
        .await;
    assert!(run.usage_error().starts_with(
        "error: invalid value 'nope' for '--action <ACTION>': invalid action: unknown action \
         label 'nope' (expected one of: delete, download, manual, upgrade, upload, sync, \
         translated)\n"
    ));
    bazarr.assert_no_request();
}

fn episode_history_rows() -> [Vec<String>; 2] {
    [
        cells(&[
            "Time",
            "Series",
            "Episode",
            "Action",
            "Language",
            "Provider",
            "Score",
            "Upgradable",
            "Blacklisted",
        ]),
        cells(&[
            "07/09/26 14:32:01",
            "Breaking Bad",
            "1x01 Pilot",
            "Download",
            "en",
            "opensubtitles",
            "98.5%",
            "Yes",
            "No",
        ]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_history_list_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/history",
        Canned::ok(fixtures::EPISODES_HISTORY_PAGE),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "history",
                "list",
                "--page",
                "6",
                "--page-size",
                "2",
            ],
        )
        .await;
    assert_eq!(run.table(), episode_history_rows());
    assert_eq!(run.text_lines(), ["Page 6 of 69 (137 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.history()
                .episodes(
                    Paging {
                        start: Some(10),
                        length: Some(2),
                    },
                    None,
                )
                .await
        })
        .await
    );
}

/// Asserts `args`, a history list filtered to one item, returns all 60 of its
/// rows, or the page asked for, and sends only `query`.
///
/// Bazarr counts every item's history in `total`, so the reply says 137.
async fn assert_pages_one_items_history(
    args: &[&str],
    route: &'static str,
    title: &str,
    query: (&'static str, &str),
) {
    let rows: Vec<Value> = (1..=60)
        .map(|n| json!({ title: format!("Event {n}") }))
        .collect();
    let reply = json!({ "data": rows, "total": 137 });
    for (paging, events, footer) in [
        (&[][..], 1..=60, "Page 1 of 1 (60 records)"),
        (&["--page", "1"], 1..=50, "Page 1 of 2 (60 records)"),
        (&["--page", "2"], 51..=60, "Page 2 of 2 (60 records)"),
        (&["--page-size", "20"], 1..=20, "Page 1 of 3 (60 records)"),
    ] {
        let bazarr = MemoryBazarr::with_response(Method::GET, route, Canned::json(&reply));
        let run = bazarr.run("table", &[args, paging].concat()).await;
        let titles: Vec<String> = run
            .table()
            .into_iter()
            .skip(1)
            .filter_map(|row| row.get(1).cloned())
            .collect();
        let expected: Vec<String> = events.map(|n| format!("Event {n}")).collect();
        assert_eq!(titles, expected, "{paging:?}");
        assert_eq!(run.text_lines(), [footer]);
        assert_eq!(
            bazarr.single_request().query,
            [(query.0, query.1.to_owned())],
            "{paging:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_history_list_pages_one_episodes_whole_history() {
    assert_pages_one_items_history(
        &["episodes", "history", "list", "--episode-id", "42"],
        "/api/episodes/history",
        "seriesTitle",
        ("episodeid", "42"),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_history_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/history",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["episodes", "history", "list"])
        .await
        .assert_line("No episode history.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().episodes(FIRST_PAGE, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_history_list_prints_json_with_action_code_and_label() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/episodes/history",
        Canned::ok(fixtures::EPISODES_HISTORY_PAGE),
    );
    let parsed = bazarr
        .run("json", &["episodes", "history", "list"])
        .await
        .json();
    assert_eq!(parsed["total"], 137);
    assert_eq!(
        parsed["data"][0]["action"],
        json!({"code": 1, "label": "Download"})
    );
    assert_eq!(parsed["data"][0]["sonarrEpisodeId"], 42);
    assert_eq!(parsed["data"][0]["subs_id"], "abc");
    assert_eq!(parsed["data"][0]["subtitles_path"], "/tv/bb/s01e01.en.srt");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().episodes(FIRST_PAGE, None).await }).await
    );
}

fn movie_history_rows() -> [Vec<String>; 2] {
    [
        cells(&[
            "Time",
            "Title",
            "Action",
            "Language",
            "Provider",
            "Score",
            "Upgradable",
            "Blacklisted",
        ]),
        cells(&[
            "07/09/26 10:00:00",
            "Inception",
            "Upload",
            "en",
            "manual",
            "",
            "No",
            "No",
        ]),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_history_list_prints_table_and_paging_footer() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/history",
        Canned::ok(fixtures::MOVIES_HISTORY_PAGE),
    );
    let run = bazarr.run("table", &["movies", "history", "list"]).await;
    assert_eq!(run.table(), movie_history_rows());
    assert_eq!(run.text_lines(), ["Page 1 of 1 (3 records)"]);
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().movies(FIRST_PAGE, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_history_list_pages_one_movies_whole_history() {
    assert_pages_one_items_history(
        &["movies", "history", "list", "--movie-id", "3"],
        "/api/movies/history",
        "title",
        ("radarrid", "3"),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_history_list_prints_empty_message() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/history",
        Canned::json(&json!({"data": [], "total": 0})),
    );
    bazarr
        .run("table", &["movies", "history", "list"])
        .await
        .assert_line("No movie history.");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().movies(FIRST_PAGE, None).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_history_list_prints_json_with_action_code_and_label() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/movies/history",
        Canned::ok(fixtures::MOVIES_HISTORY_PAGE),
    );
    let parsed = bazarr
        .run("json", &["movies", "history", "list"])
        .await
        .json();
    assert_eq!(parsed["total"], 3);
    assert_eq!(
        parsed["data"][0]["action"],
        json!({"code": 4, "label": "Upload"})
    );
    assert_eq!(parsed["data"][0]["radarrId"], 7);
    assert_eq!(parsed["data"][0]["language"]["code2"], "en");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.history().movies(FIRST_PAGE, None).await }).await
    );
}
