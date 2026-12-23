//! Optionality of the response models: a missing key and a `null` both
//! decode to `None`, and `None` is never written back.
//!
//! Each test takes one record from a recorded fixture, removes one optional
//! key, nulls another, and checks both the decoded fields and the
//! re-serialised keys.

use bazarr_core::models::{
    Announcement, AudioLanguage, Backup, Badges, DirectoryEntry, EmbeddedSubtitleTrack, Episode,
    EpisodeBlacklistEntry, EpisodeHistoryEntry, ExternalSubtitleTrack, GuessitInfo,
    HistoryStatPoint, HistoryStats, JobId, Language, LanguageProfile, LibrarySearchResult, Movie,
    MovieBlacklistEntry, MovieHistoryEntry, MovieId, Ping, ProfileId, ProfileItem,
    ProviderSearchResult, ProviderStatus, Series, SeriesId, Subtitle, SubtitleCue,
    SubtitleLanguage, SubtitleTime, SubtitleTracks, SystemHealthIssue, SystemJob, SystemLogEntry,
    SystemRelease, SystemStatus, SystemTask, WantedEpisode, WantedMovie, WebhookTestResult,
};
use bazarr_core::models::{AudioTrack, EpisodeId};
use bazarr_core::testing::fixtures;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::fmt::Debug;

/// Reads the record at `pointer` in the fixture called `name`.
fn record(name: &str, pointer: &str) -> Value {
    let fixture = fixtures::ALL
        .iter()
        .find(|fixture| fixture.name == name)
        .unwrap();
    let body: Value = serde_json::from_str(fixture.body).unwrap();
    body.pointer(pointer).unwrap().clone()
}

/// Decodes the fixture record with `removed` deleted and `nulled` set to
/// `null`, and checks that re-serialising writes neither key.
fn decode_sparse<T: DeserializeOwned + Serialize>(
    name: &str,
    pointer: &str,
    removed: &str,
    nulled: &str,
) -> T {
    let mut value = record(name, pointer);
    let object = value.as_object_mut().unwrap();
    assert!(object.remove(removed).is_some(), "{name}: no `{removed}`");
    assert!(object.contains_key(nulled), "{name}: no `{nulled}`");
    object.insert(nulled.to_owned(), Value::Null);
    let model: T = serde_json::from_value(value).unwrap();
    let written = serde_json::to_value(&model).unwrap();
    assert!(written.get(removed).is_none(), "{name}: wrote `{removed}`");
    assert!(written.get(nulled).is_none(), "{name}: wrote `{nulled}`");
    model
}

/// Decodes `{}` into a model with no required field and checks it equals its
/// default, which serialises as `{}`.
fn decode_empty<T: DeserializeOwned + Serialize + Default + PartialEq + Debug>() {
    let model: T = serde_json::from_value(json!({})).unwrap();
    assert_eq!(model, T::default());
    assert_eq!(serde_json::to_value(&model).unwrap(), json!({}));
}

/// Decodes a model from just its id, and checks it writes only that id back.
fn decode_id_only<T: DeserializeOwned + Serialize>(id: &Value) -> T {
    let model: T = serde_json::from_value(id.clone()).unwrap();
    assert_eq!(&serde_json::to_value(&model).unwrap(), id);
    model
}

#[test]
fn library_models_read_missing_and_null_as_none() {
    let series: Series = decode_sparse("series_page", "/data/0", "title", "monitored");
    assert_eq!((series.title, series.monitored), (None, None));
    assert_eq!(series.sonarr_series_id, SeriesId::new(1).unwrap());

    let episode: Episode = decode_sparse("episodes", "/data/0", "season", "sonarrSeriesId");
    assert_eq!((episode.season, episode.sonarr_series_id), (None, None));

    let movie: Movie = decode_sparse("movies_page", "/data/0", "title", "missing_subtitles");
    assert_eq!((movie.title, movie.missing_subtitles), (None, None));

    let wanted: WantedEpisode =
        decode_sparse("episodes_wanted_page", "/data/0", "tags", "sonarrSeriesId");
    assert_eq!((wanted.tags, wanted.sonarr_series_id), (None, None));

    let wanted_movie: WantedMovie = decode_sparse("movies_wanted_page", "/data/0", "title", "tags");
    assert_eq!((wanted_movie.title, wanted_movie.tags), (None, None));

    let profile: LanguageProfile = decode_sparse("language_profiles", "/0", "name", "items");
    assert_eq!((profile.name, profile.items), (None, None));

    let item: ProfileItem = decode_sparse("language_profiles", "/0/items/0", "id", "hi");
    assert_eq!((item.id, item.hi), (None, None));

    let subtitle: Subtitle = decode_sparse("episodes", "/data/0/subtitles/0", "forced", "hi");
    assert_eq!((subtitle.forced, subtitle.hi), (None, None));

    let audio: AudioLanguage =
        decode_sparse("series_page", "/data/0/audio_language/0", "name", "code2");
    assert_eq!((audio.name, audio.code2), (None, None));
}

#[test]
fn shared_models_read_missing_and_null_as_none() {
    let language: SubtitleLanguage =
        decode_sparse("episodes", "/data/0/missing_subtitles/0", "forced", "hi");
    assert_eq!((language.forced, language.hi), (None, None));
}

#[test]
fn subtitle_models_read_missing_and_null_as_none() {
    let tracks: SubtitleTracks = decode_sparse(
        "subtitles_tracks",
        "/data",
        "audio_tracks",
        "external_subtitles_tracks",
    );
    assert_eq!(
        (tracks.audio_tracks, tracks.external_subtitles_tracks),
        (None, None)
    );

    let audio: AudioTrack =
        decode_sparse("subtitles_tracks", "/data/audio_tracks/0", "name", "stream");
    assert_eq!((audio.name, audio.stream), (None, None));

    let embedded: EmbeddedSubtitleTrack = decode_sparse(
        "subtitles_tracks",
        "/data/embedded_subtitles_tracks/0",
        "forced",
        "hearing_impaired",
    );
    assert_eq!((embedded.forced, embedded.hearing_impaired), (None, None));

    let external: ExternalSubtitleTrack = decode_sparse(
        "subtitles_tracks",
        "/data/external_subtitles_tracks/0",
        "forced",
        "hearing_impaired",
    );
    assert_eq!((external.forced, external.hearing_impaired), (None, None));

    let info: GuessitInfo = decode_sparse("subtitles_info", "/data/0", "season", "episode");
    assert_eq!((info.season, info.episode), (None, None));

    let cue: SubtitleCue = decode_sparse("subtitles_contents", "/data/0", "index", "start");
    assert_eq!((cue.index, cue.start), (None, None));

    let time: SubtitleTime =
        decode_sparse("subtitles_contents", "/data/0/end", "hours", "microseconds");
    assert_eq!((time.hours, time.microseconds), (None, None));
}

#[test]
fn provider_models_read_missing_and_null_as_none() {
    let result: ProviderSearchResult =
        decode_sparse("providers_search_episode", "/data/0", "provider", "matches");
    assert_eq!((result.provider, result.matches), (None, None));

    let status: ProviderStatus = decode_sparse("providers_status", "/data/0", "name", "status");
    assert_eq!((status.name, status.status), (None, None));
}

#[test]
fn history_models_read_missing_and_null_as_none() {
    let episode_entry: EpisodeHistoryEntry =
        decode_sparse("episodes_history_page", "/data/0", "monitored", "action");
    assert_eq!(
        (episode_entry.monitored, episode_entry.action),
        (None, None)
    );

    let movie_entry: MovieHistoryEntry =
        decode_sparse("movies_history_page", "/data/0", "blacklisted", "radarrId");
    assert_eq!(
        (movie_entry.blacklisted, movie_entry.radarr_id),
        (None, None)
    );

    let stats: HistoryStats = decode_sparse("history_stats", "", "series", "movies");
    assert_eq!((stats.series, stats.movies), (None, None));

    let point: HistoryStatPoint = decode_sparse("history_stats", "/series/0", "date", "count");
    assert_eq!((point.date, point.count), (None, None));
}

#[test]
fn blacklist_models_read_missing_and_null_as_none() {
    let episode_entry: EpisodeBlacklistEntry = decode_sparse(
        "episodes_blacklist",
        "/data/0",
        "provider",
        "sonarrSeriesId",
    );
    assert_eq!(
        (episode_entry.provider, episode_entry.sonarr_series_id),
        (None, None)
    );

    let movie_entry: MovieBlacklistEntry =
        decode_sparse("movies_blacklist", "/data/0", "title", "radarrId");
    assert_eq!((movie_entry.title, movie_entry.radarr_id), (None, None));
}

#[test]
fn system_detail_models_read_missing_and_null_as_none() {
    let job: SystemJob = decode_sparse("system_jobs", "/data/0", "job_name", "status");
    assert_eq!((job.job_name, job.status), (None, None));
    assert_eq!(job.job_id, JobId::new(5).unwrap());

    let status: SystemStatus =
        decode_sparse("system_status", "/data", "start_time", "bazarr_version");
    assert_eq!((status.start_time, status.bazarr_version), (None, None));

    let badges: Badges = decode_sparse("badges", "", "episodes", "sonarr_signalr");
    assert_eq!((badges.episodes, badges.sonarr_signalr), (None, None));

    let task: SystemTask = decode_sparse("system_tasks", "/data/0", "interval", "job_running");
    assert_eq!((task.interval, task.job_running), (None, None));
}

#[test]
fn system_list_models_read_missing_and_null_as_none() {
    let announcement: Announcement =
        decode_sparse("system_announcements", "/data/0", "link", "dismissible");
    assert_eq!((announcement.link, announcement.dismissible), (None, None));

    let backup: Backup = decode_sparse("system_backups", "/data/0", "type", "size");
    assert_eq!((backup.kind, backup.size), (None, None));

    let release: SystemRelease = decode_sparse("system_releases", "/data/0", "body", "current");
    assert_eq!((release.body, release.current), (None, None));

    let issue: SystemHealthIssue = decode_sparse("system_health", "/data/0", "object", "issue");
    assert_eq!((issue.object, issue.issue), (None, None));

    let log: SystemLogEntry = decode_sparse("system_logs", "/data/0", "type", "message");
    assert_eq!((log.kind, log.message), (None, None));

    let language: Language = decode_sparse("system_languages", "/0", "enabled", "name");
    assert_eq!((language.enabled, language.name), (None, None));

    let dir_entry: DirectoryEntry = decode_sparse("directory_entries", "/0", "children", "name");
    assert_eq!((dir_entry.children, dir_entry.name), (None, None));

    let result: WebhookTestResult =
        decode_sparse("webhook_test_success", "/data", "success", "message");
    assert_eq!((result.success, result.message), (None, None));

    let found: LibrarySearchResult = decode_sparse("system_search", "/0", "title", "year");
    assert_eq!((found.title, found.year), (None, None));

    let ping: Ping = serde_json::from_value(json!({ "status": null })).unwrap();
    assert_eq!(ping.status, None);
}

#[test]
fn models_with_only_an_id_decode_from_that_id() {
    let series: Series = decode_id_only(&json!({ "sonarrSeriesId": 1 }));
    assert_eq!(series.sonarr_series_id, SeriesId::new(1).unwrap());
    let episode: Episode = decode_id_only(&json!({ "sonarrEpisodeId": 2 }));
    assert_eq!(episode.sonarr_episode_id, EpisodeId::new(2).unwrap());
    let movie: Movie = decode_id_only(&json!({ "radarrId": 3 }));
    assert_eq!(movie.radarr_id, MovieId::new(3).unwrap());
    let wanted: WantedEpisode = decode_id_only(&json!({ "sonarrEpisodeId": 4 }));
    assert_eq!(wanted.sonarr_episode_id, EpisodeId::new(4).unwrap());
    let wanted_movie: WantedMovie = decode_id_only(&json!({ "radarrId": 5 }));
    assert_eq!(wanted_movie.radarr_id, MovieId::new(5).unwrap());
    let profile: LanguageProfile = decode_id_only(&json!({ "profileId": 6 }));
    assert_eq!(profile.profile_id, ProfileId::new(6).unwrap());
    let job: SystemJob = decode_id_only(&json!({ "job_id": 7 }));
    assert_eq!(job.job_id, JobId::new(7).unwrap());
    let task: SystemTask = decode_id_only(&json!({ "job_id": "update_series" }));
    assert_eq!(task.job_id, "update_series");
}

#[test]
fn models_without_an_id_decode_from_an_empty_object() {
    decode_empty::<AudioLanguage>();
    decode_empty::<Subtitle>();
    decode_empty::<ProfileItem>();
    decode_empty::<SubtitleLanguage>();
    decode_empty::<AudioTrack>();
    decode_empty::<EmbeddedSubtitleTrack>();
    decode_empty::<ExternalSubtitleTrack>();
    decode_empty::<SubtitleTracks>();
    decode_empty::<GuessitInfo>();
    decode_empty::<SubtitleTime>();
    decode_empty::<SubtitleCue>();
    decode_empty::<ProviderSearchResult>();
    decode_empty::<ProviderStatus>();
    decode_empty::<EpisodeHistoryEntry>();
    decode_empty::<MovieHistoryEntry>();
    decode_empty::<HistoryStatPoint>();
    decode_empty::<HistoryStats>();
    decode_empty::<EpisodeBlacklistEntry>();
    decode_empty::<MovieBlacklistEntry>();
    decode_empty::<Ping>();
    decode_empty::<SystemLogEntry>();
    decode_empty::<Badges>();
    decode_empty::<WebhookTestResult>();
    decode_empty::<SystemStatus>();
    decode_empty::<DirectoryEntry>();
    decode_empty::<Announcement>();
    decode_empty::<Backup>();
    decode_empty::<SystemRelease>();
    decode_empty::<SystemHealthIssue>();
    decode_empty::<Language>();
    decode_empty::<LibrarySearchResult>();
}
