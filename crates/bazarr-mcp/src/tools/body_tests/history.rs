//! Body tests for the history tools: episode/movie history pages and the
//! aggregated stats.

use serde_json::{Value, json};

use bazarr_core::testing::{fixtures, request_of};
use bazarr_core::{
    Method, models::HistoryAction, models::HistoryStatsOptions, models::HistoryTimeFrame,
    models::Paging,
};

use super::{Coverage, FIRST_PAGE};
use crate::test_support::{ToolHarness, fixture_json};

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_list_history",
        list_episode_history_without_paging_or_filter,
    ),
    ("bazarr_list_history", list_episode_history_with_paging),
    (
        "bazarr_list_history",
        list_episode_history_pages_one_episodes_whole_history,
    ),
    (
        "bazarr_list_history",
        list_movie_history_without_paging_or_filter,
    ),
    (
        "bazarr_list_history",
        list_movie_history_pages_one_movies_whole_history,
    ),
    (
        "bazarr_get_history_stats",
        get_history_stats_without_filters_sends_no_time_frame,
    ),
    (
        "bazarr_get_history_stats",
        get_history_stats_passes_the_typed_action,
    ),
    (
        "bazarr_get_history_stats",
        get_history_stats_rejects_an_unknown_action_label_before_any_request,
    ),
    (
        "bazarr_list_history",
        list_episode_history_given_a_movie_id_is_refused_before_any_request,
    ),
];

/// Asserts `page` is the mapped [`fixtures::EPISODES_HISTORY_PAGE`] with `total`
/// records.
fn assert_episode_history(page: &Value, total: &Value) {
    assert_eq!(page["media_type"], "episode");
    assert_eq!(&page["total_records"], total);
    let row = &page["items"][0];
    assert_eq!(row["action"], json!({"code": 1, "label": "Download"}));
    assert_eq!(row["sonarrEpisodeId"], 42);
    assert_eq!(row["seriesTitle"], "Breaking Bad");
    assert_eq!(row["subs_id"], "abc");
    assert_eq!(row["language"]["code2"], "en");
}

/// Asserts `page` is the mapped [`fixtures::MOVIES_HISTORY_PAGE`] with `total` records.
fn assert_movie_history(page: &Value, total: &Value) {
    assert_eq!(page["media_type"], "movie");
    assert_eq!(&page["total_records"], total);
    let row = &page["items"][0];
    assert_eq!(row["action"], json!({"code": 4, "label": "Upload"}));
    assert_eq!(row["radarrId"], 7);
    assert_eq!(row["title"], "Inception");
}

#[tokio::test]
async fn list_episode_history_without_paging_or_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/history",
        fixtures::EPISODES_HISTORY_PAGE,
    );

    let result = harness
        .call("bazarr_list_history", json!({"media_type": "episode"}))
        .await;

    harness
        .expect_request(request_of(async |c| c.history().episodes(FIRST_PAGE, None).await).await);
    assert_episode_history(result.structured(), &json!(137));
}

#[tokio::test]
async fn list_episode_history_with_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/history",
        fixtures::EPISODES_HISTORY_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_history",
            json!({"media_type": "episode", "page": 3, "page_size": 10}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.history()
                .episodes(
                    Paging {
                        start: Some(20),
                        length: Some(10),
                    },
                    None,
                )
                .await
        })
        .await,
    );
    assert_episode_history(result.structured(), &json!(137));
}

/// Asserts a `media_type` history filtered by `id` to one item pages all 60
/// of its rows and sends only `query`.
///
/// Bazarr counts every item's history in `total`, so the reply says 137.
async fn assert_pages_one_items_history(
    media_type: &str,
    id: (&str, u32),
    route: &'static str,
    title: &str,
    query: &'static str,
) {
    let rows: Vec<Value> = (1..=60)
        .map(|n| json!({ title: format!("Event {n}") }))
        .collect();
    let reply = json!({ "data": rows, "total": 137 });
    for (page, events) in [(1, 1..=25), (2, 26..=50), (3, 51..=60)] {
        let harness = ToolHarness::start();
        harness.respond_json(Method::GET, route, &reply);

        let result = harness
            .call(
                "bazarr_list_history",
                json!({ "media_type": media_type, "page": page, id.0: id.1 }),
            )
            .await;

        let structured = result.structured();
        let titles: Vec<&str> = structured["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row[title].as_str())
            .collect();
        let expected: Vec<String> = events.map(|n| format!("Event {n}")).collect();
        assert_eq!(titles, expected, "page {page}");
        assert_eq!(structured["total_records"], 60);
        let requests = harness.recorded_requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].query, [(query, id.1.to_string())]);
    }
}

#[tokio::test]
async fn list_episode_history_pages_one_episodes_whole_history() {
    assert_pages_one_items_history(
        "episode",
        ("episode_id", 42),
        "/api/episodes/history",
        "seriesTitle",
        "episodeid",
    )
    .await;
}

#[tokio::test]
async fn list_movie_history_without_paging_or_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/history",
        fixtures::MOVIES_HISTORY_PAGE,
    );

    let result = harness
        .call("bazarr_list_history", json!({"media_type": "movie"}))
        .await;

    harness.expect_request(request_of(async |c| c.history().movies(FIRST_PAGE, None).await).await);
    assert_movie_history(result.structured(), &json!(3));
}

#[tokio::test]
async fn list_movie_history_pages_one_movies_whole_history() {
    assert_pages_one_items_history(
        "movie",
        ("movie_id", 7),
        "/api/movies/history",
        "title",
        "radarrid",
    )
    .await;
}

#[tokio::test]
async fn get_history_stats_without_filters_sends_no_time_frame() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/history/stats", fixtures::HISTORY_STATS);

    let result = harness.call("bazarr_get_history_stats", json!({})).await;

    harness.expect_request(
        request_of(async |c| c.history().stats(&HistoryStatsOptions::default()).await).await,
    );
    assert_eq!(result.structured(), &fixture_json(fixtures::HISTORY_STATS));
}

#[tokio::test]
async fn get_history_stats_passes_the_typed_action() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/history/stats", fixtures::HISTORY_STATS);

    let result = harness
        .call(
            "bazarr_get_history_stats",
            json!({
                "time_frame": "week",
                "action": "Download",
                "provider": "opensubtitles",
                "language": "English"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.history()
                .stats(&HistoryStatsOptions {
                    time_frame: Some(HistoryTimeFrame::Week),
                    action: Some(HistoryAction::Download),
                    provider: Some("opensubtitles".to_owned()),
                    language: Some("English".to_owned()),
                })
                .await
        })
        .await,
    );
    assert_eq!(result.structured()["series"][0]["count"], 3);
    assert_eq!(result.structured()["movies"][0]["date"], "2026-07-01");
}

#[tokio::test]
async fn get_history_stats_rejects_an_unknown_action_label_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/history/stats", fixtures::HISTORY_STATS);

    let result = harness
        .call("bazarr_get_history_stats", json!({"action": "nope"}))
        .await;

    harness.expect_no_requests();
    assert_eq!(
        result.error_text(),
        "invalid_arguments: action: invalid action: unknown action label 'nope' (expected one of: \
         delete, download, manual, upgrade, upload, sync, translated)"
    );
}

#[tokio::test]
async fn list_episode_history_given_a_movie_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_list_history",
            json!({"media_type": "episode", "movie_id": 7}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid movie_id: media_type episode takes no movie_id"
    );
    harness.expect_no_requests();
}
