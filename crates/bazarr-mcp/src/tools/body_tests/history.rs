//! Body tests for the history tools: episode/movie history pages and the
//! aggregated stats.

use serde_json::{Value, json};

use bazarr_core::testing::{fixtures, request_of};
use bazarr_core::{
    Method, models::EpisodeId, models::HistoryAction, models::HistoryStatsOptions,
    models::HistoryTimeFrame, models::MovieId, models::Paging,
};

use super::{Coverage, FIRST_PAGE};
use crate::test_support::{ToolHarness, fixture_json};

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_list_history",
        list_episode_history_without_paging_or_filter,
    ),
    (
        "bazarr_list_history",
        list_episode_history_with_paging_and_filter,
    ),
    (
        "bazarr_list_history",
        list_movie_history_without_paging_or_filter,
    ),
    (
        "bazarr_list_history",
        list_movie_history_with_paging_and_filter,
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
async fn list_episode_history_with_paging_and_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/history",
        fixtures::EPISODES_HISTORY_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_history",
            json!({"media_type": "episode", "page_size": 10, "episode_id": 42}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.history()
                .episodes(
                    Paging {
                        start: Some(0),
                        length: Some(10),
                    },
                    Some(EpisodeId::new(42).unwrap()),
                )
                .await
        })
        .await,
    );
    // The id filter makes Bazarr return every match, so the page is the
    // first of the returned set.
    assert_episode_history(result.structured(), &json!(1));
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
async fn list_movie_history_with_paging_and_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/history",
        fixtures::MOVIES_HISTORY_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_history",
            json!({"media_type": "movie", "page": 5, "page_size": 5, "movie_id": 7}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.history()
                .movies(
                    Paging {
                        start: Some(20),
                        length: Some(5),
                    },
                    Some(MovieId::new(7).unwrap()),
                )
                .await
        })
        .await,
    );
    let page = result.structured();
    assert_eq!(page["count"], 0);
    assert_eq!(page["total_records"], 1);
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
        "invalid action: unknown action label 'nope' (expected one of: delete, download, manual, \
         upgrade, upload, sync, translated)"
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
