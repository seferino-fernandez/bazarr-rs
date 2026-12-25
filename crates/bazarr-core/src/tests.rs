//! Checks each endpoint's response decoding without a server: recorded
//! Bazarr bodies from `tests/fixtures/v1.6.2/` go through the endpoint's own decoder.

use crate::call::Call;
use crate::models::{EpisodeId, MovieId, Page, Paging};
use crate::test_support::*;
use crate::wire::Pairs;
use serde_json::{Value, json};

mod build {
    pub(crate) use crate::history::build::{episodes_history, movies_history};
    pub(crate) use crate::library::build::{episodes_wanted, movies_wanted};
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
fn lists_filtered_by_id_are_paged_from_every_matching_row() {
    fn check<T>(call: Call<Page<T>>, query: &[(&'static str, &str)], row: &Value) {
        let body = json!({ "data": vec![row; 7], "total": 137 }).to_string();
        let page = call.decode.apply(body.as_bytes()).unwrap();
        assert_eq!((page.data.len(), page.total), (2, 7), "{query:?}");
        let query: Pairs = query
            .iter()
            .map(|(key, value)| (*key, value.to_string().into()))
            .collect();
        assert_eq!(wire(call).query, query);
    }

    let paging = Paging {
        start: Some(5),
        length: Some(3),
    };
    let episodes = [10, 11].map(|id| EpisodeId::new(id).unwrap());
    let movies = [7, 8].map(|id| MovieId::new(id).unwrap());
    check(
        build::episodes_wanted(paging, &episodes),
        &[("episodeid[]", "10"), ("episodeid[]", "11")],
        &json!({ "sonarrSeriesId": 1, "sonarrEpisodeId": 10 }),
    );
    check(
        build::movies_wanted(paging, &movies),
        &[("radarrid[]", "7"), ("radarrid[]", "8")],
        &json!({ "radarrId": 7 }),
    );
    check(
        build::episodes_history(paging, Some(episodes[0])),
        &[("episodeid", "10")],
        &json!({}),
    );
    check(
        build::movies_history(paging, Some(movies[0])),
        &[("radarrid", "7")],
        &json!({}),
    );
}
