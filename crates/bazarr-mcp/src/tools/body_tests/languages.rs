//! Body tests for the language tools: languages, language profiles, and
//! assigning or clearing the profile of series or movies.

use serde_json::json;

use bazarr_core::testing::{fixtures, request_of};
use bazarr_core::{Method, models::MovieId, models::ProfileId, models::SeriesId};

use super::Coverage;
use crate::test_support::ToolHarness;

pub(super) const COVERAGE: Coverage = &[
    ("bazarr_list_languages", list_languages_wraps_the_bare_array),
    (
        "bazarr_list_languages",
        list_languages_history_sends_history,
    ),
    (
        "bazarr_list_language_profiles",
        list_language_profiles_wraps_the_bare_array,
    ),
    ("bazarr_set_profile", set_series_profile_on_one_series),
    (
        "bazarr_set_profile",
        set_series_profile_sends_profile_id_for_every_series,
    ),
    ("bazarr_set_profile", set_movie_profile_on_one_movie),
    (
        "bazarr_set_profile",
        set_movie_profile_sends_profile_id_for_every_movie,
    ),
    (
        "bazarr_clear_profile",
        clear_series_profile_clears_every_series,
    ),
    (
        "bazarr_clear_profile",
        clear_movie_profile_clears_every_movie,
    ),
    (
        "bazarr_set_profile",
        profile_tools_refuse_an_empty_id_list_before_any_request,
    ),
    (
        "bazarr_set_profile",
        profile_tools_refuse_an_empty_id_list_before_any_request,
    ),
    (
        "bazarr_clear_profile",
        profile_tools_refuse_an_empty_id_list_before_any_request,
    ),
    (
        "bazarr_clear_profile",
        profile_tools_refuse_an_empty_id_list_before_any_request,
    ),
    (
        "bazarr_set_profile",
        profile_tools_refuse_the_other_kinds_ids_before_any_request,
    ),
    (
        "bazarr_clear_profile",
        profile_tools_refuse_the_other_kinds_ids_before_any_request,
    ),
];

#[tokio::test]
async fn list_languages_wraps_the_bare_array() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/system/languages",
        fixtures::SYSTEM_LANGUAGES,
    );

    let result = harness.call("bazarr_list_languages", json!({})).await;

    harness.expect_request(request_of(async |c| c.languages().list().await).await);
    let languages = result.structured();
    assert_eq!(languages["count"], 2);
    assert_eq!(languages["items"][0]["code2"], "en");
    assert_eq!(languages["items"][0]["enabled"], true);
    assert_eq!(
        languages["items"][1].get("code3"),
        None,
        "compact by default"
    );
    assert_eq!(languages["items"][1]["enabled"], false);
}

#[tokio::test]
async fn list_languages_history_sends_history() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/system/languages",
        fixtures::SYSTEM_LANGUAGES_HISTORY,
    );

    let result = harness
        .call("bazarr_list_languages", json!({"history": true}))
        .await;

    harness.expect_request(request_of(async |c| c.languages().in_history().await).await);
    let languages = result.structured();
    assert_eq!(languages["count"], 2);
    assert_eq!(languages["items"][1]["code2"], "fr");
    assert_eq!(languages["items"][1]["enabled"], false);
}

#[tokio::test]
async fn list_language_profiles_wraps_the_bare_array() {
    let harness = ToolHarness::start();
    harness.respond_fixture(
        Method::GET,
        "/api/system/languages/profiles",
        fixtures::LANGUAGE_PROFILES,
    );

    let result = harness
        .call("bazarr_list_language_profiles", json!({}))
        .await;

    harness.expect_request(request_of(async |c| c.languages().profiles().await).await);
    let profiles = result.structured();
    assert_eq!(profiles["count"], 1);
    assert_eq!(profiles["items"][0]["profileId"], 1);
    assert_eq!(profiles["items"][0]["name"], "English");
    assert_eq!(
        profiles["items"][0].get("items"),
        None,
        "compact by default"
    );
}

#[tokio::test]
async fn set_series_profile_on_one_series() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/series");

    let result = harness
        .call(
            "bazarr_set_profile",
            json!({"media_type": "series", "series_ids": [1], "profile_id": 3}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .set_profile(
                    &const { [SeriesId::new(1).unwrap()] },
                    Some(ProfileId::new(3).unwrap()),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "set_profile", "seriesIds": [1], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn set_series_profile_sends_profile_id_for_every_series() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/series");

    let result = harness
        .call(
            "bazarr_set_profile",
            json!({"media_type": "series", "series_ids": [1, 2], "profile_id": 3}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .set_profile(
                    &const { [SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()] },
                    Some(ProfileId::new(3).unwrap()),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "set_profile", "seriesIds": [1, 2], "count": 2, "queued": false}),
    );
}

#[tokio::test]
async fn set_movie_profile_on_one_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies");

    let result = harness
        .call(
            "bazarr_set_profile",
            json!({"media_type": "movie", "movie_ids": [4], "profile_id": 3}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .set_profile(
                    &const { [MovieId::new(4).unwrap()] },
                    Some(ProfileId::new(3).unwrap()),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "set_profile", "movieIds": [4], "count": 1, "queued": false}),
    );
}

#[tokio::test]
async fn set_movie_profile_sends_profile_id_for_every_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies");

    let result = harness
        .call(
            "bazarr_set_profile",
            json!({"media_type": "movie", "movie_ids": [4, 5], "profile_id": 3}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .set_profile(
                    &const { [MovieId::new(4).unwrap(), MovieId::new(5).unwrap()] },
                    Some(ProfileId::new(3).unwrap()),
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "set_profile", "movieIds": [4, 5], "count": 2, "queued": false}),
    );
}

#[tokio::test]
async fn clear_series_profile_clears_every_series() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/series");

    let result = harness
        .call(
            "bazarr_clear_profile",
            json!({"media_type": "series", "series_ids": [1, 2]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.series()
                .set_profile(
                    &const { [SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()] },
                    None,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "clear_profile", "seriesIds": [1, 2], "count": 2, "queued": false}),
    );
}

#[tokio::test]
async fn clear_movie_profile_clears_every_movie() {
    let harness = ToolHarness::start();
    harness.respond_no_content(Method::POST, "/api/movies");

    let result = harness
        .call(
            "bazarr_clear_profile",
            json!({"media_type": "movie", "movie_ids": [4, 5]}),
        )
        .await;

    harness.expect_request(
        request_of(async |c| {
            c.movies()
                .set_profile(
                    &const { [MovieId::new(4).unwrap(), MovieId::new(5).unwrap()] },
                    None,
                )
                .await
        })
        .await,
    );
    result.assert_receipt(
        &json!({"operation": "clear_profile", "movieIds": [4, 5], "count": 2, "queued": false}),
    );
}

#[tokio::test]
async fn profile_tools_refuse_an_empty_id_list_before_any_request() {
    let harness = ToolHarness::start();
    for (tool, arguments, message) in [
        (
            "bazarr_set_profile",
            json!({"media_type": "series", "series_ids": [], "profile_id": 3}),
            "invalid_arguments: series_ids must contain at least one id",
        ),
        (
            "bazarr_set_profile",
            json!({"media_type": "movie", "movie_ids": [], "profile_id": 3}),
            "invalid_arguments: movie_ids must contain at least one id",
        ),
        (
            "bazarr_clear_profile",
            json!({"media_type": "series", "series_ids": []}),
            "invalid_arguments: series_ids must contain at least one id",
        ),
        (
            "bazarr_clear_profile",
            json!({"media_type": "movie", "movie_ids": []}),
            "invalid_arguments: movie_ids must contain at least one id",
        ),
    ] {
        let result = harness.call(tool, arguments.clone()).await;
        assert_eq!(result.error_text(), message, "{tool} {arguments}");
    }
    harness.expect_no_requests();
}

#[tokio::test]
async fn profile_tools_refuse_the_other_kinds_ids_before_any_request() {
    let harness = ToolHarness::start();
    for (tool, arguments, message) in [
        (
            "bazarr_set_profile",
            json!({"media_type": "series", "series_ids": [1], "movie_ids": [4], "profile_id": 3}),
            "invalid_arguments: invalid movie_ids: media_type series takes no movie_ids",
        ),
        (
            "bazarr_clear_profile",
            json!({"media_type": "movie", "series_ids": [1]}),
            "invalid_arguments: invalid series_ids: media_type movie takes no series_ids",
        ),
        (
            "bazarr_clear_profile",
            json!({"media_type": "movie"}),
            "invalid_arguments: movie_ids must contain at least one id",
        ),
    ] {
        let result = harness.call(tool, arguments.clone()).await;
        assert_eq!(result.error_text(), message, "{tool} {arguments}");
    }
    harness.expect_no_requests();
}
