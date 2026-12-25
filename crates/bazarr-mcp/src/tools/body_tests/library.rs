//! Body tests for the library tools (series, episodes, movies, their tags,
//! title search) and the wanted lists.

use serde_json::{Value, json};

use bazarr_core::testing::{fixtures, request_of};
use bazarr_core::{
    Method, models::EpisodeId, models::EpisodeSelector, models::LibraryKind, models::LibraryQuery,
    models::MovieId, models::MovieSort, models::Paging, models::ProfileFilter, models::ProfileId,
    models::SeriesId, models::SeriesSort, models::SortOrder,
};

use super::{Coverage, FIRST_PAGE};
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    ("bazarr_list_library", list_series_without_paging_or_filter),
    ("bazarr_list_library", list_series_with_paging),
    ("bazarr_list_library", list_series_with_an_id_filter),
    (
        "bazarr_list_library",
        list_series_with_sort_no_profile_and_tags,
    ),
    ("bazarr_list_episodes", list_episodes_by_episode_ids),
    (
        "bazarr_list_episodes",
        list_episodes_needs_one_kind_of_id_before_any_request,
    ),
    ("bazarr_list_episodes", list_episodes_by_series_ids_only),
    ("bazarr_list_library", list_movies_without_paging_or_filter),
    ("bazarr_list_library", list_movies_verbose_with_paging),
    ("bazarr_list_library", list_movies_with_an_id_filter),
    (
        "bazarr_list_library",
        list_movies_with_profile_and_flag_filters,
    ),
    (
        "bazarr_list_library",
        list_movies_with_profile_id_and_no_profile_is_rejected_before_any_request,
    ),
    ("bazarr_list_tags", list_series_tags_wraps_the_tag_names),
    ("bazarr_list_tags", list_movie_tags_wraps_the_tag_names),
    ("bazarr_list_wanted", list_episodes_wanted_without_paging),
    ("bazarr_list_wanted", list_episodes_wanted_with_paging),
    ("bazarr_list_wanted", list_movies_wanted_without_paging),
    ("bazarr_list_wanted", list_movies_wanted_with_paging),
    (
        "bazarr_list_wanted",
        list_episodes_wanted_passes_episode_ids,
    ),
    ("bazarr_list_wanted", list_movies_wanted_sends_radarr_ids),
    (
        "bazarr_search_library",
        search_library_sends_the_query_and_wraps_the_results,
    ),
    (
        "bazarr_search_library",
        search_library_wraps_an_empty_result,
    ),
    (
        "bazarr_list_library",
        list_library_of_series_given_radarr_ids_is_refused_before_any_request,
    ),
    (
        "bazarr_list_library",
        list_library_of_movies_sorted_by_a_series_column_is_refused_before_any_request,
    ),
    (
        "bazarr_list_library",
        list_library_sorted_by_an_unknown_column_names_the_columns_before_any_request,
    ),
    (
        "bazarr_list_library",
        list_library_of_movies_takes_a_column_both_kinds_share,
    ),
    (
        "bazarr_list_wanted",
        list_wanted_movies_given_episode_ids_is_refused_before_any_request,
    ),
    (
        "bazarr_list_library",
        lists_given_an_empty_id_filter_are_refused_before_any_request,
    ),
    (
        "bazarr_list_wanted",
        lists_given_an_empty_id_filter_are_refused_before_any_request,
    ),
];

/// Asserts `page` is the mapped [`fixtures::SERIES_PAGE`].
fn assert_series_page(page: &Value) {
    assert_eq!(page["media_type"], "series");
    assert_eq!(page["total_records"], 137);
    let series = &page["items"][0];
    assert_eq!(series["sonarrSeriesId"], 1);
    assert_eq!(series["title"], "Breaking Bad");
    assert_eq!(series["episodeMissingCount"], 3);
    assert_eq!(series["profileId"], 4);
    assert_eq!(series.get("audio_language"), None, "compact by default");
}

/// Asserts `page` is the compact view of [`fixtures::MOVIES_PAGE`].
fn assert_movie_page(page: &Value) {
    assert_eq!(page["media_type"], "movie");
    assert_eq!(page["total_records"], 1);
    let movie = &page["items"][0];
    assert_eq!(movie["radarrId"], 7);
    assert_eq!(movie["title"], "Arrival");
    assert_eq!(movie["year"], "2016");
    assert_eq!(movie.get("imdbId"), None, "compact by default");
}

#[tokio::test]
async fn list_series_without_paging_or_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series", fixtures::SERIES_PAGE);

    let result = harness
        .call("bazarr_list_library", json!({"media_type": "series"}))
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_series_page(result.structured());
}

#[tokio::test]
async fn list_series_with_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series", fixtures::SERIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "series", "page_size": 10}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: Paging {
                        start: Some(0),
                        length: Some(10),
                    },
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_series_page(result.structured());
}

#[tokio::test]
async fn list_series_with_an_id_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series", fixtures::SERIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "series", "series_ids": [1, 2]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ids: vec![SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()],
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_series_page(result.structured());
}

#[tokio::test]
async fn list_episodes_by_episode_ids() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/episodes", fixtures::EPISODES);

    let result = harness
        .call("bazarr_list_episodes", json!({"episode_ids": [10, 11]}))
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.episodes()
                .list(
                    &EpisodeSelector::episodes(vec![
                        EpisodeId::new(10).unwrap(),
                        EpisodeId::new(11).unwrap(),
                    ])
                    .unwrap(),
                )
                .await
        })
        .await,
    );
    let episodes = result.structured();
    assert_eq!(episodes["count"], 1);
    let episode = &episodes["items"][0];
    assert_eq!(episode["sonarrEpisodeId"], 10);
    assert_eq!(episode["season"], 1);
    assert_eq!(episode["episode"], 2);
    assert_eq!(episode.get("subtitles"), None, "compact by default");
    assert_eq!(episode["missing_subtitles"][0]["code2"], "fr");
}

#[tokio::test]
async fn list_episodes_needs_one_kind_of_id_before_any_request() {
    for (arguments, error) in [
        (
            json!({}),
            "invalid selector: specify at least one series id or episode id",
        ),
        (
            json!({"series_ids": [1], "episode_ids": [10]}),
            "invalid selector: specify series ids or episode ids, not both",
        ),
    ] {
        let harness = ToolHarness::start();
        harness.respond_fixture(Method::GET, "/api/episodes", fixtures::EMPTY_ENVELOPE);

        let result = harness.call("bazarr_list_episodes", arguments).await;

        harness.expect_no_requests();
        assert_eq!(result.error_text(), error);
    }
}

#[tokio::test]
async fn list_episodes_by_series_ids_only() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/episodes", fixtures::EMPTY_ENVELOPE);

    let result = harness
        .call("bazarr_list_episodes", json!({"series_ids": [1]}))
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.episodes()
                .list(&EpisodeSelector::series(vec![SeriesId::new(1).unwrap()]).unwrap())
                .await
        })
        .await,
    );
    assert!(!result.is_error());
}

#[tokio::test]
async fn list_movies_without_paging_or_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call("bazarr_list_library", json!({"media_type": "movie"}))
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_movie_page(result.structured());
}

#[tokio::test]
async fn list_movies_verbose_with_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "page": 3, "verbose": true}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: Paging {
                        start: Some(50),
                        length: Some(25),
                    },
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    let page = result.structured();
    assert_eq!(
        (page["page"].clone(), page["page_size"].clone()),
        (json!(3), json!(25))
    );
    let movie = &page["items"][0];
    assert_eq!(movie["imdbId"], "tt2543164");
    assert_eq!(movie["subtitles"][0]["path"], "/movies/arrival.en.srt");
}

#[tokio::test]
async fn list_movies_with_an_id_filter() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "movie_ids": [7]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    ids: vec![MovieId::new(7).unwrap()],
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_movie_page(result.structured());
}

/// Asserts `page` is the mapped [`fixtures::EPISODES_WANTED_PAGE`] with `total` records.
fn assert_wanted_episodes(page: &Value, total: &Value) {
    assert_eq!(page["media_type"], "episode");
    assert_eq!(&page["total_records"], total);
    let wanted = &page["items"][0];
    assert_eq!(wanted["sonarrEpisodeId"], 10);
    assert_eq!(wanted["seriesTitle"], "Breaking Bad");
    assert_eq!(wanted["episode_number"], "1x02");
    assert_eq!(wanted["missing_subtitles"][0]["code2"], "fr");
}

/// Asserts `page` is the mapped [`fixtures::MOVIES_WANTED_PAGE`] with `total` records.
fn assert_wanted_movies(page: &Value, total: &Value) {
    assert_eq!(page["media_type"], "movie");
    assert_eq!(&page["total_records"], total);
    let wanted = &page["items"][0];
    assert_eq!(wanted["radarrId"], 7);
    assert_eq!(wanted["title"], "Arrival");
    assert_eq!(wanted["missing_subtitles"][0]["hi"], true);
}

#[tokio::test]
async fn list_episodes_wanted_without_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/wanted",
        fixtures::EPISODES_WANTED_PAGE,
    );

    let result = harness
        .call("bazarr_list_wanted", json!({"media_type": "episode"}))
        .await;

    harness.expect_request(request_of(async |c| c.wanted().episodes(FIRST_PAGE, &[]).await).await);
    assert_wanted_episodes(result.structured(), &json!(12));
}

#[tokio::test]
async fn list_episodes_wanted_with_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/wanted",
        fixtures::EPISODES_WANTED_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_wanted",
            json!({"media_type": "episode", "page_size": 5}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.wanted()
                .episodes(
                    Paging {
                        start: Some(0),
                        length: Some(5),
                    },
                    &[],
                )
                .await
        })
        .await,
    );
    assert_wanted_episodes(result.structured(), &json!(12));
}

#[tokio::test]
async fn list_movies_wanted_without_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/wanted",
        fixtures::MOVIES_WANTED_PAGE,
    );

    let result = harness
        .call("bazarr_list_wanted", json!({"media_type": "movie"}))
        .await;

    harness.expect_request(request_of(async |c| c.wanted().movies(FIRST_PAGE, &[]).await).await);
    assert_wanted_movies(result.structured(), &json!(3));
}

#[tokio::test]
async fn list_movies_wanted_with_paging() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/wanted",
        fixtures::MOVIES_WANTED_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_wanted",
            json!({"media_type": "movie", "page": 2, "page_size": 5}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.wanted()
                .movies(
                    Paging {
                        start: Some(5),
                        length: Some(5),
                    },
                    &[],
                )
                .await
        })
        .await,
    );
    assert_wanted_movies(result.structured(), &json!(3));
}

#[tokio::test]
async fn list_episodes_wanted_passes_episode_ids() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/episodes/wanted",
        fixtures::EPISODES_WANTED_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_wanted",
            json!({"media_type": "episode", "episode_ids": [10, 11]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.wanted()
                .episodes(
                    FIRST_PAGE,
                    &const { [EpisodeId::new(10).unwrap(), EpisodeId::new(11).unwrap()] },
                )
                .await
        })
        .await,
    );
    assert_wanted_episodes(result.structured(), &json!(1));
}

#[tokio::test]
async fn list_movies_wanted_sends_radarr_ids() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/movies/wanted",
        fixtures::MOVIES_WANTED_PAGE,
    );

    let result = harness
        .call(
            "bazarr_list_wanted",
            json!({"media_type": "movie", "movie_ids": [7]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.wanted()
                .movies(FIRST_PAGE, &const { [MovieId::new(7).unwrap()] })
                .await
        })
        .await,
    );
    assert_wanted_movies(result.structured(), &json!(1));
}

#[tokio::test]
async fn search_library_sends_the_query_and_wraps_the_results() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/system/searches", fixtures::SYSTEM_SEARCH);

    let result = harness
        .call("bazarr_search_library", json!({"query": "breaking"}))
        .await;

    harness.expect_request(request_of(async |c| c.system().search("breaking").await).await);
    let found = result.structured();
    assert_eq!(found["count"], 2);
    let series = &found["items"][0];
    assert_eq!(series["title"], "Breaking Bad");
    assert_eq!(series["year"], "2008");
    assert_eq!(series["sonarrSeriesId"], 12);
    assert_eq!(series.get("radarrId"), None);
    assert_eq!(series.get("poster"), None, "compact by default");
    let movie = &found["items"][1];
    assert_eq!(movie["title"], "El Camino: A Breaking Bad Movie");
    assert_eq!(movie["year"], "2019");
    assert_eq!(movie.get("sonarrSeriesId"), None);
    assert_eq!(movie["radarrId"], 7);
}

#[tokio::test]
async fn search_library_wraps_an_empty_result() {
    let harness = ToolHarness::start();
    harness.respond_json(Method::GET, "/api/system/searches", &json!([]));

    let result = harness
        .call("bazarr_search_library", json!({"query": "nothing matches"}))
        .await;

    harness.expect_request(request_of(async |c| c.system().search("nothing matches").await).await);
    assert_eq!(
        result.structured(),
        &json!({"items": [], "count": 0, "page": 1, "page_size": 25, "total_records": 0})
    );
}

#[tokio::test]
async fn list_series_with_sort_no_profile_and_tags() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series", fixtures::SERIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({
                "media_type": "series",
                "sort_by": "episode_missing_count",
                "sort_order": "desc",
                "no_profile": true,
                "tags": ["4k", "anime"]
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    sort_by: Some(SeriesSort::EpisodeMissingCount),
                    sort_order: Some(SortOrder::Desc),
                    profile: Some(ProfileFilter::NoProfile),
                    tags: vec!["4k".to_owned(), "anime".to_owned()],
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_series_page(result.structured());
}

#[tokio::test]
async fn list_movies_with_profile_and_flag_filters() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({
                "media_type": "movie",
                "sort_by": "created_at",
                "monitored": true,
                "profile_id": 3,
                "missing": false,
                "audio_language": "English"
            }),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    sort_by: Some(MovieSort::CreatedAt),
                    profile: Some(ProfileFilter::Id(ProfileId::new(3).unwrap())),
                    monitored: Some(true),
                    missing: Some(false),
                    audio_language: Some("English".to_owned()),
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_movie_page(result.structured());
}

#[tokio::test]
async fn list_movies_with_profile_id_and_no_profile_is_rejected_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "profile_id": 3, "no_profile": true}),
        )
        .await;

    harness.expect_no_requests();
    assert_eq!(
        result.error_text(),
        "invalid profile: set either profile_id or no_profile, not both"
    );
}

#[tokio::test]
async fn list_series_tags_wraps_the_tag_names() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series/tags", fixtures::TAGS);

    let result = harness
        .call("bazarr_list_tags", json!({"media_type": "series"}))
        .await;

    harness.expect_request(request_of(async |c| c.library().tags(LibraryKind::Series).await).await);
    assert_eq!(
        result.structured(),
        &json!({
            "items": ["4k", "anime"],
            "count": 2,
            "page": 1,
            "page_size": 25,
            "total_records": 2
        })
    );
}

#[tokio::test]
async fn list_movie_tags_wraps_the_tag_names() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies/tags", fixtures::TAGS);

    let result = harness
        .call("bazarr_list_tags", json!({"media_type": "movie"}))
        .await;

    harness.expect_request(request_of(async |c| c.library().tags(LibraryKind::Movie).await).await);
    assert_eq!(
        result.structured(),
        &json!({
            "items": ["4k", "anime"],
            "count": 2,
            "page": 1,
            "page_size": 25,
            "total_records": 2
        })
    );
}

#[tokio::test]
async fn list_series_with_unknown_field_is_rejected_before_any_request() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/series", fixtures::SERIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({ "media_type": "series", "profileid": 3 }),
        )
        .await;

    assert!(result.is_error(), "unknown field was accepted: {result:?}");
    assert!(
        result.error_text().contains("unknown field `profileid`"),
        "unexpected error: {}",
        result.error_text()
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn list_library_of_series_given_radarr_ids_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "series", "movie_ids": [7]}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid movie_ids: media_type series takes no movie_ids"
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn list_library_of_movies_sorted_by_a_series_column_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "sort_by": "episodeFileCount"}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid sort_by: media_type movie cannot sort by episodeFileCount"
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn list_library_sorted_by_an_unknown_column_names_the_columns_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "sort_by": "rating"}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid_arguments: sort_by: expected a series column (title, year, episodeFileCount, \
         episodeMissingCount, profileId, createdAtTimestamp) or a movie column (title, year, \
         profileId, audio_language, createdAtTimestamp)"
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn list_library_of_movies_takes_a_column_both_kinds_share() {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, "/api/movies", fixtures::MOVIES_PAGE);

    let result = harness
        .call(
            "bazarr_list_library",
            json!({"media_type": "movie", "sort_by": "profileId"}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .list(&LibraryQuery {
                    paging: FIRST_PAGE,
                    sort_by: Some(MovieSort::ProfileId),
                    ..Default::default()
                })
                .await
        })
        .await,
    );
    assert_movie_page(result.structured());
}

#[tokio::test]
async fn list_wanted_movies_given_episode_ids_is_refused_before_any_request() {
    let harness = ToolHarness::start();

    let result = harness
        .call(
            "bazarr_list_wanted",
            json!({"media_type": "movie", "episode_ids": [10]}),
        )
        .await;

    assert_eq!(
        result.error_text(),
        "invalid episode_ids: media_type movie takes no episode_ids"
    );
    harness.expect_no_requests();
}

#[tokio::test]
async fn lists_given_an_empty_id_filter_are_refused_before_any_request() {
    let harness = ToolHarness::start();

    for (tool, media_type, filter) in [
        ("bazarr_list_library", "series", "series_ids"),
        ("bazarr_list_library", "movie", "movie_ids"),
        ("bazarr_list_wanted", "episode", "episode_ids"),
        ("bazarr_list_wanted", "movie", "movie_ids"),
    ] {
        let result = harness
            .call(tool, json!({"media_type": media_type, filter: []}))
            .await;

        assert_eq!(
            result.error_text(),
            format!("{filter} must contain at least one id")
        );
        harness.expect_no_requests();
    }
}
