//! Checks each endpoint's response decoding without a server: recorded
//! Bazarr bodies from `tests/fixtures/v1.6.2/` go through the endpoint's own decoder.

use crate::test_support::*;
use crate::{
    models::EpisodeId, models::LibraryQuery, models::MovieId, models::Paging, models::SeriesId,
};

mod build {
    pub(crate) use crate::history::build::{episodes_history, movies_history};
    pub(crate) use crate::library::build::{episodes_wanted, movies_wanted, series_list};
    pub(crate) use crate::system::build::{badges, system_ping, system_releases, system_tasks};
}

#[test]
fn decodes_bare_ping_and_badges() {
    assert_eq!(
        decode(&build::system_ping(), "system_ping")
            .status
            .as_deref(),
        Some("OK")
    );
    let badges = decode(&build::badges(), "badges");
    assert_eq!(badges.episodes, Some(3));
    assert_eq!(badges.status, Some(2));
    assert_eq!(badges.sonarr_signalr.as_deref(), Some("LIVE"));
    assert_eq!(badges.radarr_signalr.as_deref(), Some("DOWN"));
}

#[test]
fn decodes_system_releases_and_tasks() {
    let releases = decode(&build::system_releases(), "system_releases");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].name.as_deref(), Some("v1.6.0"));
    assert_eq!(releases[0].date.as_deref(), Some("2026-01-15"));
    assert_eq!(releases[0].current, Some(true));
    assert_eq!(releases[0].body.as_deref().map(<[_]>::len), Some(2));

    let tasks = decode(&build::system_tasks(), "system_tasks");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].job_id, "update_series");
    assert_eq!(
        tasks[0].name.as_deref(),
        Some("Update Series list from Sonarr")
    );
    assert_eq!(tasks[0].job_running, Some(false));
    assert_eq!(tasks[0].next_run_in.as_deref(), Some("in 42 minutes"));
}

#[test]
fn id_filtered_wanted_and_history_pages_have_no_total() {
    // An id filter makes Bazarr ignore paging, so the body's `total` is dropped.
    let wanted_episodes = decode(
        &build::episodes_wanted(Paging::default(), &const { [EpisodeId::new(10).unwrap()] }),
        "episodes_wanted_page",
    );
    assert_eq!(wanted_episodes.total, None);
    assert_eq!(wanted_episodes.data.len(), 1);
    let wanted_movies = decode(
        &build::movies_wanted(Paging::default(), &const { [MovieId::new(7).unwrap()] }),
        "movies_wanted_page",
    );
    assert_eq!(wanted_movies.total, None);
    let episode_history = decode(
        &build::episodes_history(Paging::default(), Some(EpisodeId::new(42).unwrap())),
        "episodes_history_page",
    );
    assert_eq!(episode_history.total, None);
    let movie_history = decode(
        &build::movies_history(Paging::default(), Some(MovieId::new(7).unwrap())),
        "movies_history_page",
    );
    assert_eq!(movie_history.total, None);

    // The library lists page the filtered set, so their total stays.
    let series = decode(
        &build::series_list(&LibraryQuery {
            ids: vec![SeriesId::new(1).unwrap()],
            ..LibraryQuery::default()
        }),
        "series_page_filtered",
    );
    assert_eq!(series.total, Some(2));
}
