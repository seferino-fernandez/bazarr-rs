//! Body tests for the blacklist tools: list, add and delete, for episodes and
//! movies.

use serde_json::{Value, json};

use bazarr_core::testing::{fixtures, request_of};
use bazarr_core::{
    Method, models::BlacklistAddOptions, models::BlacklistSelector, models::EpisodeId,
    models::MediaKind, models::MediaTarget, models::MovieId, models::Paging,
    models::ProviderSubtitle, models::SeriesId,
};

use super::Coverage;
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    (
        "bazarr_list_blacklist",
        list_episode_blacklist_without_paging,
    ),
    (
        "bazarr_list_blacklist",
        list_episode_blacklist_pages_every_row_in_the_adapter,
    ),
    ("bazarr_list_blacklist", list_movie_blacklist_without_paging),
    (
        "bazarr_list_blacklist",
        list_movie_blacklist_verbose_returns_whole_rows,
    ),
    (
        "bazarr_add_blacklist",
        add_blacklist_for_an_episode_passes_every_field,
    ),
    (
        "bazarr_add_blacklist",
        add_blacklist_for_a_movie_passes_every_field,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_an_episode_all_clears_everything,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_an_episode_one_entry,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_an_episode_rejects_a_mixed_selector_before_any_request,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_a_movie_all_clears_everything,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_a_movie_one_entry,
    ),
    (
        "bazarr_delete_blacklist",
        delete_blacklist_for_a_movie_rejects_a_partial_selector_before_any_request,
    ),
    (
        "bazarr_add_blacklist",
        add_blacklist_for_an_episode_without_series_id_is_refused_before_any_request,
    ),
    (
        "bazarr_add_blacklist",
        add_blacklist_for_a_movie_with_series_id_is_refused_before_any_request,
    ),
];

/// The core's refusal of a selector that is neither `all` nor a full entry.
const SELECTOR_ERROR: &str =
    "invalid_arguments: invalid selector: specify either all, or both a provider and a subtitle id";

/// Asserts `items` is the mapped [`fixtures::EPISODES_BLACKLIST`].
fn assert_episode_rows(items: &Value) {
    assert_eq!(items["media_type"], "episode");
    assert_eq!(items["count"], 1);
    let row = &items["items"][0];
    assert_eq!(row["seriesTitle"], "Breaking Bad");
    assert_eq!(row["sonarrSeriesId"], 1);
    assert_eq!(row["subs_id"], "abc");
    assert_eq!(row["language"]["code2"], "en");
}

/// Asserts `items` is the mapped [`fixtures::MOVIES_BLACKLIST`].
fn assert_movie_rows(items: &Value) {
    assert_eq!(items["media_type"], "movie");
    assert_eq!(items["count"], 1);
    let row = &items["items"][0];
    assert_eq!(row["radarrId"], 7);
    assert_eq!(row["subs_id"], "xyz");
    assert_eq!(row["language"]["forced"], true);
}

#[tokio::test]
async fn list_episode_blacklist_without_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/blacklist",
        fixtures::EPISODES_BLACKLIST,
    );

    let result = harness
        .call("bazarr_list_blacklist", json!({"media_type": "episode"}))
        .await;

    harness.expect_request(
        request_of(async |c| c.blacklist().episodes(Paging::default()).await).await,
    );
    assert_episode_rows(result.structured());
}

#[tokio::test]
async fn list_episode_blacklist_pages_every_row_in_the_adapter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/blacklist",
        fixtures::EPISODES_BLACKLIST,
    );

    let result = harness
        .call(
            "bazarr_list_blacklist",
            json!({"media_type": "episode", "page": 2, "page_size": 10}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| c.blacklist().episodes(Paging::default()).await).await,
    );
    let page = result.structured();
    assert_eq!(page["media_type"], "episode");
    assert_eq!(page["count"], 0);
    assert_eq!(page["page"], 2);
    assert_eq!(page["page_size"], 10);
    assert_eq!(page["total_records"], 1);
}

#[tokio::test]
async fn list_movie_blacklist_without_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/blacklist",
        fixtures::MOVIES_BLACKLIST,
    );

    let result = harness
        .call("bazarr_list_blacklist", json!({"media_type": "movie"}))
        .await;

    harness
        .expect_request(request_of(async |c| c.blacklist().movies(Paging::default()).await).await);
    assert_movie_rows(result.structured());
}

#[tokio::test]
async fn list_movie_blacklist_verbose_returns_whole_rows() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/blacklist",
        fixtures::MOVIES_BLACKLIST,
    );
    harness.respond_fixture(
        Method::GET,
        "/api/movies/blacklist",
        fixtures::MOVIES_BLACKLIST,
    );

    let compact = harness
        .call("bazarr_list_blacklist", json!({"media_type": "movie"}))
        .await;
    let verbose = harness
        .call(
            "bazarr_list_blacklist",
            json!({"media_type": "movie", "verbose": true}),
        )
        .await;

    assert_movie_rows(verbose.structured());
    assert_eq!(
        compact.structured()["items"][0].get("parsed_timestamp"),
        None
    );
    assert_eq!(
        verbose.structured()["items"][0]["parsed_timestamp"],
        "07/09/26 10:00:00"
    );
}

#[tokio::test]
async fn add_blacklist_for_an_episode_passes_every_field() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/episodes/blacklist");

    let result = harness
        .call(
            "bazarr_add_blacklist",
            json!({
                "media_type": "episode",
                "id": 42,
                "series_id": 1,
                "provider": "opensubtitles",
                "subs_id": "abc",
                "language": "en",
                "subtitles_path": "/tv/bb/s01e01.en.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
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
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "add_blacklist", "episodeIds": [42], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn add_blacklist_for_a_movie_passes_every_field() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies/blacklist");

    let result = harness
        .call(
            "bazarr_add_blacklist",
            json!({
                "media_type": "movie",
                "id": 7,
                "provider": "opensubtitles",
                "subs_id": "xyz",
                "language": "es",
                "subtitles_path": "/movies/inception.es.srt"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.blacklist()
                .add(
                    MediaTarget::Movie(MovieId::new(7).unwrap()),
                    &ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "xyz".to_owned(),
                    },
                    &BlacklistAddOptions {
                        language: "es".to_owned(),
                        subtitles_path: "/movies/inception.es.srt".to_owned(),
                    },
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "add_blacklist", "movieIds": [7], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn delete_blacklist_for_an_episode_all_clears_everything() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/episodes/blacklist");

    let result = harness
        .call(
            "bazarr_delete_blacklist",
            json!({"media_type": "episode", "all": true}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.blacklist()
                .delete(MediaKind::Episode, &BlacklistSelector::All)
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "delete_blacklist", "count": 0, "queued": false}));
}

#[tokio::test]
async fn delete_blacklist_for_an_episode_one_entry() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/episodes/blacklist");

    let result = harness
        .call(
            "bazarr_delete_blacklist",
            json!({"media_type": "episode", "provider": "opensubtitles", "subs_id": "42"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.blacklist()
                .delete(
                    MediaKind::Episode,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "42".to_owned(),
                    }),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "delete_blacklist", "subtitleIds": ["42"], "count": 1, "queued": false}));
}

#[tokio::test]
async fn delete_blacklist_for_an_episode_rejects_a_mixed_selector_before_any_request() {
    for arguments in [
        json!({"media_type": "episode", "provider": "opensubtitles"}),
        json!({
            "media_type": "episode",
            "all": true,
            "provider": "opensubtitles",
            "subs_id": "42",
        }),
    ] {
        let harness = ToolHarness::start();
        harness.respond_no_content(Method::DELETE, "/api/episodes/blacklist");

        let result = harness
            .call("bazarr_delete_blacklist", arguments.clone())
            .await;

        harness.expect_no_requests();
        assert_eq!(result.error_text(), SELECTOR_ERROR, "{arguments}");
    }
}

#[tokio::test]
async fn delete_blacklist_for_a_movie_all_clears_everything() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/movies/blacklist");

    let result = harness
        .call(
            "bazarr_delete_blacklist",
            json!({"media_type": "movie", "all": true}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.blacklist()
                .delete(MediaKind::Movie, &BlacklistSelector::All)
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "delete_blacklist", "count": 0, "queued": false}));
}

#[tokio::test]
async fn delete_blacklist_for_a_movie_one_entry() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/movies/blacklist");

    let result = harness
        .call(
            "bazarr_delete_blacklist",
            json!({"media_type": "movie", "provider": "opensubtitles", "subs_id": "42"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.blacklist()
                .delete(
                    MediaKind::Movie,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "42".to_owned(),
                    }),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(&json!({"operation": "delete_blacklist", "subtitleIds": ["42"], "count": 1, "queued": false}));
}

#[tokio::test]
async fn delete_blacklist_for_a_movie_rejects_a_partial_selector_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::DELETE, "/api/movies/blacklist");

    let result = harness
        .call(
            "bazarr_delete_blacklist",
            json!({"media_type": "movie", "subs_id": "42"}),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), SELECTOR_ERROR);
}

#[tokio::test]
async fn add_blacklist_for_an_episode_without_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/episodes/blacklist");

    let result = harness
        .call(
            "bazarr_add_blacklist",
            json!({
                "media_type": "episode",
                "id": 42,
                "provider": "opensubtitles",
                "subs_id": "abc",
                "language": "en",
                "subtitles_path": "/tv/bb/s01e01.en.srt"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::EPISODE_NEEDS_SERIES_ID);
}

#[tokio::test]
async fn add_blacklist_for_a_movie_with_series_id_is_refused_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies/blacklist");

    let result = harness
        .call(
            "bazarr_add_blacklist",
            json!({
                "media_type": "movie",
                "id": 7,
                "series_id": 1,
                "provider": "opensubtitles",
                "subs_id": "xyz",
                "language": "es",
                "subtitles_path": "/movies/inception.es.srt"
            }),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(result.error_text(), super::MOVIE_TAKES_NO_SERIES_ID);
}
