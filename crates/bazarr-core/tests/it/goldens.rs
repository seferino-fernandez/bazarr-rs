//! Model goldens: what the client keeps of every recorded response.
//!
//! Bazarr's spec declares no response schemas, so each recorded fixture is
//! the source of truth for its shape. Every fixture is decoded through the
//! client call that reads its route, and the re-serialised model is
//! snapshotted. The same body with an unknown key added to every object must
//! decode to the same model, and the re-serialised model must decode back to
//! an equal value.

use std::fmt::Debug;

use bazarr_core::models::{
    EpisodeId, EpisodeSelector, FileBrowserSource, HistoryStatsOptions, LibraryKind, LibraryQuery,
    MediaRef, MovieId, Paging, SeriesId,
};
use bazarr_core::testing::fixtures::{self, Fixture};
use bazarr_core::testing::{Canned, InMemory};
use bazarr_core::{BazarrClient, Result};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Answers `route` with `body` and decodes it through `call`.
fn decode<T>(
    fixture: &Fixture,
    route: &'static str,
    body: &str,
    call: &impl AsyncFn(&BazarrClient, &'static str) -> Result<T>,
) -> T {
    let upstream = InMemory::new();
    upstream.respond(fixture.method.clone(), route, Canned::ok(body));
    let client = upstream.client();
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(call(&client, route))
        .unwrap_or_else(|err| panic!("{} on {route}: {err}", fixture.name))
}

/// Adds `"futureField": 1` to every object in `value`.
fn with_future_field(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.values_mut().for_each(with_future_field);
            object.insert("futureField".to_owned(), Value::from(1));
        }
        Value::Array(items) => items.iter_mut().for_each(with_future_field),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Checks one fixture on every route it answers and snapshots the model.
fn golden<T>(fixture: &Fixture, call: &impl AsyncFn(&BazarrClient, &'static str) -> Result<T>)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let name = fixture.name;
    let mut future: Value = serde_json::from_str(fixture.body).unwrap();
    with_future_field(&mut future);
    let future = future.to_string();

    let (first, others) = fixture.routes.split_first().unwrap();
    let model = decode(fixture, first, fixture.body, call);
    for route in others {
        assert_eq!(
            decode(fixture, route, fixture.body, call),
            model,
            "{name} on {route}"
        );
    }
    for route in fixture.routes {
        assert_eq!(
            decode(fixture, route, &future, call),
            model,
            "{name} with an unknown field on {route}"
        );
    }

    let written = serde_json::to_value(&model).unwrap();
    let again: T = serde_json::from_value(written.clone())
        .unwrap_or_else(|err| panic!("{name} does not decode its own output: {err}"));
    assert_eq!(again, model, "{name} round trip");

    insta::assert_json_snapshot!(name, written);
}

/// Picks the library a tags route lists.
fn tags_kind(route: &str) -> LibraryKind {
    if route == "/api/movies/tags" {
        LibraryKind::Movie
    } else {
        LibraryKind::Series
    }
}

/// Picks the file browser a files route reads.
fn browser(route: &str) -> FileBrowserSource {
    match route {
        "/api/files/sonarr" => FileBrowserSource::Sonarr,
        "/api/files/radarr" => FileBrowserSource::Radarr,
        _ => FileBrowserSource::Bazarr,
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one flat arm per fixture reads better than splitting the table"
)]
fn every_fixture_decodes_drops_unknown_fields_and_round_trips() {
    let episode = MediaRef::Episode(EpisodeId::new(10).unwrap());
    let movie = MediaRef::Movie(MovieId::new(7).unwrap());
    let series = EpisodeSelector::new(vec![SeriesId::new(1).unwrap()], Vec::new()).unwrap();
    for fixture in fixtures::ALL {
        match fixture.name {
            "badges" => golden(fixture, &async |c, _| c.system().badges().await),
            "directory_entries" => golden(fixture, &async |c, route| {
                c.filesystem().browse(browser(route), None).await
            }),
            "empty_envelope" | "system_announcements" => {
                golden(fixture, &async |c, _| c.announcements().list().await);
            }
            "episodes" | "episodes_subtitle_ids" => {
                golden(fixture, &async |c, _| c.episodes().list(&series).await);
            }
            "episodes_blacklist" => golden(fixture, &async |c, _| {
                c.blacklist().episodes(Paging::default()).await
            }),
            "episodes_history_null_action"
            | "episodes_history_page"
            | "episodes_history_unknown_action" => golden(fixture, &async |c, _| {
                c.history().episodes(Paging::default(), None).await
            }),
            "episodes_wanted_page" => golden(fixture, &async |c, _| {
                c.wanted().episodes(Paging::default(), &[]).await
            }),
            "history_stats" => golden(fixture, &async |c, _| {
                c.history().stats(&HistoryStatsOptions::default()).await
            }),
            "language_profiles"
            | "language_profiles_original_format_bool"
            | "language_profiles_original_format_int"
            | "language_profiles_original_format_string" => {
                golden(fixture, &async |c, _| c.languages().profiles().await);
            }
            "movies_blacklist" => golden(fixture, &async |c, _| {
                c.blacklist().movies(Paging::default()).await
            }),
            "movies_history_page" => golden(fixture, &async |c, _| {
                c.history().movies(Paging::default(), None).await
            }),
            "movies_page" | "movies_page_subtitle_ids" => golden(fixture, &async |c, _| {
                c.movies().list(&LibraryQuery::default()).await
            }),
            "movies_wanted_page" => golden(fixture, &async |c, _| {
                c.wanted().movies(Paging::default(), &[]).await
            }),
            "providers_search_episode" => {
                golden(fixture, &async |c, _| c.providers().search(episode).await);
            }
            "providers_search_movie" => {
                golden(fixture, &async |c, _| c.providers().search(movie).await);
            }
            "providers_status" => golden(fixture, &async |c, _| c.providers().status().await),
            "providers_status_history" => {
                golden(fixture, &async |c, _| c.providers().in_history().await);
            }
            "series_page" | "series_page_filtered" => golden(fixture, &async |c, _| {
                c.series().list(&LibraryQuery::default()).await
            }),
            "subtitles_contents" | "subtitles_contents_many" => {
                golden(fixture, &async |c, _| {
                    c.subtitles().contents("/a.srt").await
                });
            }
            "subtitles_info" => golden(fixture, &async |c, _| {
                c.subtitles().info(["a.en.srt"]).await
            }),
            "subtitles_tracks" => golden(fixture, &async |c, _| {
                c.subtitles().tracks("/a.mkv", Some(episode)).await
            }),
            "system_backups" => golden(fixture, &async |c, _| c.backups().list().await),
            "system_health" => golden(fixture, &async |c, _| c.system().health().await),
            "system_jobs" | "system_jobs_canceled" | "system_jobs_null_progress" => {
                golden(fixture, &async |c, _| c.jobs().list(None, None).await);
            }
            "system_languages" => golden(fixture, &async |c, _| c.languages().list().await),
            "system_languages_history" => {
                golden(fixture, &async |c, _| c.languages().in_history().await);
            }
            "system_logs" => golden(fixture, &async |c, _| c.logs().list().await),
            "system_ping" => golden(fixture, &async |c, _| c.system().ping().await),
            "system_releases" => golden(fixture, &async |c, _| c.system().releases().await),
            "system_search" | "system_search_null_fields" => {
                golden(fixture, &async |c, _| c.system().search("the").await);
            }
            "system_status" => golden(fixture, &async |c, _| c.system().status().await),
            "system_tasks" => golden(fixture, &async |c, _| c.tasks().list().await),
            "tags" => golden(fixture, &async |c, route| {
                c.library().tags(tags_kind(route)).await
            }),
            "webhook_test_failed" | "webhook_test_raised" | "webhook_test_success" => {
                golden(fixture, &async |c, _| c.webhooks().test().await);
            }
            other => panic!("fixture {other} has no golden"),
        }
    }
}
