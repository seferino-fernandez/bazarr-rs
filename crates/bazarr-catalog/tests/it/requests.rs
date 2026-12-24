//! Pins the exact request every operation sends: method, route, query pairs
//! in wire order, and body.
//!
//! Each row drives the public client against the in-memory transport and
//! compares the one request it records, so a query pair that is added,
//! removed, renamed or reordered fails here, and so does an operation that
//! no row reaches.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use bazarr_catalog::Operation;
use bazarr_catalog::ops::{blacklist, history, library, providers, subtitles, system};
use bazarr_core::BazarrClient;
use bazarr_core::Method;
use bazarr_core::models::{
    BlacklistAddOptions, BlacklistSelector, EpisodeId, EpisodeSelector, FileBrowserSource,
    HistoryAction, HistoryStatsOptions, HistoryTimeFrame, JobAction, JobId, JobQueue, JobStatus,
    LibraryKind, LibraryQuery, LibraryRef, MediaKind, MediaRef, MediaTarget, MovieId, MovieSort,
    Paging, ProfileFilter, ProfileId, ProviderGrabOptions, ProviderSubtitle, SeriesId, SeriesSort,
    SortOrder, SubtitleDeleteOptions, SubtitleFlags, SubtitleModOptions, SubtitleSyncOptions,
    SubtitleTranslateOptions, SubtitleUpload, SyncRatio, TargetedAction, TranslateSource,
};
use bazarr_core::testing::{Recorded, RecordedBody, request_of};

use crate::common::names;

/// One request-table row: the case, the operation it reaches, the request the
/// client sent, and the request it must send.
pub(crate) type Case = (&'static str, &'static str, Recorded, Recorded);

fn row<O: Operation>(case: &'static str, actual: Recorded, expected: Recorded) -> Case {
    (case, O::SPEC.name, actual, expected)
}

/// Runs one typed call against a fresh in-memory transport and returns the
/// one request it sent.
fn capture<R>(call: impl AsyncFnOnce(&BazarrClient) -> R) -> Recorded {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a current-thread runtime")
        .block_on(request_of(call))
}

/// Describes an expected request with no body.
fn expect(method: Method, route: &str, query: &[(&'static str, &str)]) -> Recorded {
    Recorded {
        method,
        route: route.to_owned(),
        query: query
            .iter()
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect(),
        body: RecordedBody::None,
    }
}

/// Describes an expected `POST` with one multipart `file` part.
fn expect_upload(
    route: &str,
    query: &[(&'static str, &str)],
    filename: &str,
    bytes: &[u8],
) -> Recorded {
    Recorded {
        body: RecordedBody::Multipart {
            field: "file",
            filename: filename.to_owned(),
            bytes: bytes.to_vec(),
        },
        ..expect(Method::POST, route, query)
    }
}

/// Writes `bytes` to `name` under `dir` and opens it as an upload.
fn upload(dir: &Path, name: &str, bytes: &[u8]) -> SubtitleUpload {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    SubtitleUpload::from_path(&path).unwrap()
}

fn flags(forced: bool, hi: bool) -> SubtitleFlags {
    SubtitleFlags { forced, hi }
}

fn paging(start: Option<u32>, length: Option<u32>) -> Paging {
    Paging { start, length }
}

fn provider_subtitle(provider: &str, subs_id: &str) -> ProviderSubtitle {
    ProviderSubtitle {
        provider: provider.to_owned(),
        subs_id: subs_id.to_owned(),
    }
}

fn ratio(value: f64) -> SyncRatio {
    SyncRatio::try_from(value).unwrap()
}

fn episodes(series_ids: &[u32], episode_ids: &[u32]) -> EpisodeSelector {
    EpisodeSelector::new(
        series_ids
            .iter()
            .map(|id| SeriesId::new(*id).unwrap())
            .collect(),
        episode_ids
            .iter()
            .map(|id| EpisodeId::new(*id).unwrap())
            .collect(),
    )
    .unwrap()
}

fn blacklist(all: bool, provider: Option<&str>, subs_id: Option<&str>) -> BlacklistSelector {
    BlacklistSelector::from_parts(all, provider.map(str::to_owned), subs_id.map(str::to_owned))
        .unwrap()
}

fn mod_options(mod_name: &str, language: &str, path: &str) -> SubtitleModOptions {
    SubtitleModOptions {
        mod_name: mod_name.to_owned(),
        language: language.to_owned(),
        path: path.to_owned(),
    }
}

/// Lists every operation's request, including each optional or tri-state
/// combination worth pinning and each argument that selects the route.
#[expect(
    clippy::too_many_lines,
    reason = "one flat table row per request case reads better than splitting it"
)]
pub(crate) fn request_table() -> Vec<Case> {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();

    let every_series_filter = LibraryQuery {
        paging: paging(Some(0), Some(25)),
        sort_by: Some(SeriesSort::EpisodeMissingCount),
        sort_order: Some(SortOrder::Desc),
        monitored: Some(false),
        profile: Some(ProfileFilter::NoProfile),
        missing: Some(true),
        audio_language: Some("English".to_string()),
        tags: vec!["4k".to_string(), "anime".to_string()],
        ..LibraryQuery::default()
    };
    let gss_and_reference = SubtitleSyncOptions {
        gss: Some(true),
        reference: Some("a:0".to_string()),
        ..SubtitleSyncOptions::default()
    };
    let explicit_false_and_quality = SubtitleSyncOptions {
        max_offset_seconds: Some(60),
        no_fix_framerate: Some(false),
        gss: Some(false),
        quality_min_score: Some(ratio(0.5)),
        quality_max_offset_seconds: Some(30),
        quality_max_framerate_deviation: Some(ratio(0.25)),
        ..SubtitleSyncOptions::default()
    };
    let forced_hi_sync = SubtitleSyncOptions {
        flags: flags(true, true),
        no_fix_framerate: Some(true),
        ..SubtitleSyncOptions::default()
    };
    let plain_translate = SubtitleTranslateOptions::default();
    let hi_original_translate = SubtitleTranslateOptions {
        flags: flags(false, true),
        original_format: true,
    };

    vec![
        row::<system::GetSystemStatus>(
            "system_status",
            capture(async |client| client.system().status().await),
            expect(Method::GET, "/api/system/status", &[]),
        ),
        row::<system::ListSystemHealthIssues>(
            "system_health",
            capture(async |client| client.system().health().await),
            expect(Method::GET, "/api/system/health", &[]),
        ),
        row::<system::PingSystem>(
            "system_ping",
            capture(async |client| client.system().ping().await),
            expect(Method::GET, "/api/system/ping", &[]),
        ),
        row::<system::ListSystemReleases>(
            "system_releases",
            capture(async |client| client.system().releases().await),
            expect(Method::GET, "/api/system/releases", &[]),
        ),
        row::<system::GetSystemBadges>(
            "badges",
            capture(async |client| client.system().badges().await),
            expect(Method::GET, "/api/badges", &[]),
        ),
        row::<system::ListSystemTasks>(
            "system_tasks",
            capture(async |client| client.tasks().list().await),
            expect(Method::GET, "/api/system/tasks", &[]),
        ),
        row::<system::RunSystemTask>(
            "system_task_run",
            capture(async |client| client.tasks().run("update_series").await),
            expect(
                Method::POST,
                "/api/system/tasks",
                &[("taskid", "update_series")],
            ),
        ),
        row::<system::ListSystemLogs>(
            "system_logs",
            capture(async |client| client.logs().list().await),
            expect(Method::GET, "/api/system/logs", &[]),
        ),
        row::<system::ListSystemLogs>(
            "system_logs_window",
            capture(async |client| client.logs().list_window(25, 25).await),
            expect(Method::GET, "/api/system/logs", &[]),
        ),
        row::<system::ClearSystemLogs>(
            "system_logs_clear",
            capture(async |client| client.logs().clear().await),
            expect(Method::DELETE, "/api/system/logs", &[]),
        ),
        row::<system::ListSystemJobs>(
            "system_jobs with no filter",
            capture(async |client| client.jobs().list(None, None).await),
            expect(Method::GET, "/api/system/jobs", &[]),
        ),
        row::<system::ListSystemJobs>(
            "system_jobs with id and status",
            capture(async |client| {
                client
                    .jobs()
                    .list(Some(JobId::new(5).unwrap()), Some(JobStatus::Running))
                    .await
            }),
            expect(
                Method::GET,
                "/api/system/jobs",
                &[("id", "5"), ("status", "running")],
            ),
        ),
        row::<system::ListSystemJobs>(
            "system_jobs with status only",
            capture(async |client| client.jobs().list(None, Some(JobStatus::Failed)).await),
            expect(Method::GET, "/api/system/jobs", &[("status", "failed")]),
        ),
        row::<system::ControlSystemJob>(
            "system_job_control",
            capture(async |client| {
                client
                    .jobs()
                    .control(JobId::new(5).unwrap(), JobAction::ForceStart)
                    .await
            }),
            expect(
                Method::POST,
                "/api/system/jobs",
                &[("id", "5"), ("action", "force_start")],
            ),
        ),
        row::<system::EmptySystemJobQueue>(
            "system_jobs_empty",
            capture(async |client| client.jobs().empty(JobQueue::Failed).await),
            expect(
                Method::PATCH,
                "/api/system/jobs",
                &[("queueName", "failed")],
            ),
        ),
        row::<system::DeleteSystemJob>(
            "system_job_delete",
            capture(async |client| client.jobs().delete(JobId::new(5).unwrap()).await),
            expect(Method::DELETE, "/api/system/jobs", &[("id", "5")]),
        ),
        row::<system::ListSystemBackups>(
            "system_backups",
            capture(async |client| client.backups().list().await),
            expect(Method::GET, "/api/system/backups", &[]),
        ),
        row::<system::CreateSystemBackup>(
            "system_backup_create",
            capture(async |client| client.backups().create().await),
            expect(Method::POST, "/api/system/backups", &[]),
        ),
        row::<system::DeleteSystemBackup>(
            "system_backup_delete",
            capture(async |client| {
                client
                    .backups()
                    .delete("bazarr_backup_v1.6.2.2026.10.20.zip")
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/system/backups",
                &[("filename", "bazarr_backup_v1.6.2.2026.10.20.zip")],
            ),
        ),
        row::<system::ListSystemAnnouncements>(
            "system_announcements",
            capture(async |client| client.announcements().list().await),
            expect(Method::GET, "/api/system/announcements", &[]),
        ),
        row::<system::DismissSystemAnnouncement>(
            "system_announcement_dismiss",
            capture(async |client| {
                client
                    .announcements()
                    .dismiss("79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f")
                    .await
            }),
            expect(
                Method::POST,
                "/api/system/announcements",
                &[(
                    "hash",
                    "79fa36b4da826cdfa5c6ac4645d7f30bee2a421202212f6386b2262b75ee843f",
                )],
            ),
        ),
        row::<system::TestSystemWebhook>(
            "system_webhook_test",
            capture(async |client| client.webhooks().test().await),
            expect(Method::POST, "/api/system/webhooks/test", &[]),
        ),
        row::<library::SearchLibrary>(
            "system_search",
            capture(async |client| client.system().search("breaking").await),
            expect(
                Method::GET,
                "/api/system/searches",
                &[("query", "breaking")],
            ),
        ),
        row::<system::ListLanguages>(
            "system_languages",
            capture(async |client| client.languages().list().await),
            expect(Method::GET, "/api/system/languages", &[]),
        ),
        row::<system::ListLanguages>(
            "system_languages_in_history",
            capture(async |client| client.languages().in_history().await),
            expect(Method::GET, "/api/system/languages", &[("history", "true")]),
        ),
        row::<library::ListLanguageProfiles>(
            "language_profiles",
            capture(async |client| client.languages().profiles().await),
            expect(Method::GET, "/api/system/languages/profiles", &[]),
        ),
        row::<system::BrowseSystemFilesystem>(
            "browse_filesystem as Bazarr at the root",
            capture(async |client| {
                client
                    .filesystem()
                    .browse(FileBrowserSource::Bazarr, None)
                    .await
            }),
            expect(Method::GET, "/api/files", &[]),
        ),
        row::<system::BrowseSystemFilesystem>(
            "browse_filesystem as Sonarr with a path",
            capture(async |client| {
                client
                    .filesystem()
                    .browse(FileBrowserSource::Sonarr, Some("/tv"))
                    .await
            }),
            expect(Method::GET, "/api/files/sonarr", &[("path", "/tv")]),
        ),
        row::<system::BrowseSystemFilesystem>(
            "browse_filesystem as Radarr at the root",
            capture(async |client| {
                client
                    .filesystem()
                    .browse(FileBrowserSource::Radarr, None)
                    .await
            }),
            expect(Method::GET, "/api/files/radarr", &[]),
        ),
        row::<library::ListLibrary>(
            "series_list with the default query",
            capture(async |client| client.series().list(&LibraryQuery::default()).await),
            expect(Method::GET, "/api/series", &[]),
        ),
        row::<library::ListLibrary>(
            "series_list with ids",
            capture(async |client| {
                client
                    .series()
                    .list(&LibraryQuery {
                        ids: vec![SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()],
                        ..LibraryQuery::default()
                    })
                    .await
            }),
            expect(
                Method::GET,
                "/api/series",
                &[("seriesid[]", "1"), ("seriesid[]", "2")],
            ),
        ),
        row::<library::ListLibrary>(
            "series_list with every filter",
            capture(async |client| client.series().list(&every_series_filter).await),
            expect(
                Method::GET,
                "/api/series",
                &[
                    ("start", "0"),
                    ("length", "25"),
                    ("sort_by", "episodeMissingCount"),
                    ("sort_order", "desc"),
                    ("monitored", "false"),
                    ("profileid", "none"),
                    ("missing", "true"),
                    ("audio_language", "English"),
                    ("tags[]", "4k"),
                    ("tags[]", "anime"),
                ],
            ),
        ),
        row::<library::ListLibrary>(
            "series_list monitored with one row",
            capture(async |client| {
                client
                    .series()
                    .list(&LibraryQuery {
                        paging: paging(None, Some(1)),
                        monitored: Some(true),
                        missing: Some(false),
                        ..LibraryQuery::default()
                    })
                    .await
            }),
            expect(
                Method::GET,
                "/api/series",
                &[("length", "1"), ("monitored", "true"), ("missing", "false")],
            ),
        ),
        row::<library::ListTags>(
            "library_tags series",
            capture(async |client| client.library().tags(LibraryKind::Series).await),
            expect(Method::GET, "/api/series/tags", &[]),
        ),
        row::<library::ListLibrary>(
            "movies_list with ids, sort and a profile id",
            capture(async |client| {
                client
                    .movies()
                    .list(&LibraryQuery {
                        ids: vec![MovieId::new(7).unwrap()],
                        sort_by: Some(MovieSort::AudioLanguage),
                        profile: Some(ProfileFilter::Id(ProfileId::new(3).unwrap())),
                        ..LibraryQuery::default()
                    })
                    .await
            }),
            expect(
                Method::GET,
                "/api/movies",
                &[
                    ("radarrid[]", "7"),
                    ("sort_by", "audio_language"),
                    ("profileid", "3"),
                ],
            ),
        ),
        row::<library::ListLibrary>(
            "movies_list with the default query",
            capture(async |client| client.movies().list(&LibraryQuery::default()).await),
            expect(Method::GET, "/api/movies", &[]),
        ),
        row::<library::ListTags>(
            "library_tags movie",
            capture(async |client| client.library().tags(LibraryKind::Movie).await),
            expect(Method::GET, "/api/movies/tags", &[]),
        ),
        row::<library::ListEpisodes>(
            "episodes_list by series",
            capture(async |client| client.episodes().list(&episodes(&[1], &[])).await),
            expect(Method::GET, "/api/episodes", &[("seriesid[]", "1")]),
        ),
        row::<library::ListEpisodes>(
            "episodes_list by series and episodes",
            capture(async |client| client.episodes().list(&episodes(&[1, 2], &[10, 11])).await),
            expect(
                Method::GET,
                "/api/episodes",
                &[
                    ("seriesid[]", "1"),
                    ("seriesid[]", "2"),
                    ("episodeid[]", "10"),
                    ("episodeid[]", "11"),
                ],
            ),
        ),
        row::<library::ScanDisk>(
            "library_action series scan-disk",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Series(SeriesId::new(42).unwrap()),
                        TargetedAction::ScanDisk,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/series",
                &[("seriesid", "42"), ("action", "scan-disk")],
            ),
        ),
        row::<library::SearchMissing>(
            "library_action series search-missing",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Series(SeriesId::new(42).unwrap()),
                        TargetedAction::SearchMissing,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/series",
                &[("seriesid", "42"), ("action", "search-missing")],
            ),
        ),
        row::<library::SyncMetadata>(
            "library_action series sync",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Series(SeriesId::new(42).unwrap()),
                        TargetedAction::Sync,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/series",
                &[("seriesid", "42"), ("action", "sync")],
            ),
        ),
        row::<library::SearchWanted>(
            "library_search_wanted series",
            capture(async |client| client.library().search_wanted(LibraryKind::Series).await),
            expect(Method::PATCH, "/api/series", &[("action", "search-wanted")]),
        ),
        row::<library::ScanDisk>(
            "library_action movie scan-disk",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Movie(MovieId::new(7).unwrap()),
                        TargetedAction::ScanDisk,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/movies",
                &[("radarrid", "7"), ("action", "scan-disk")],
            ),
        ),
        row::<library::SearchMissing>(
            "library_action movie search-missing",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Movie(MovieId::new(7).unwrap()),
                        TargetedAction::SearchMissing,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/movies",
                &[("radarrid", "7"), ("action", "search-missing")],
            ),
        ),
        row::<library::SyncMetadata>(
            "library_action movie sync",
            capture(async |client| {
                client
                    .library()
                    .action(
                        LibraryRef::Movie(MovieId::new(7).unwrap()),
                        TargetedAction::Sync,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/movies",
                &[("radarrid", "7"), ("action", "sync")],
            ),
        ),
        row::<library::SearchWanted>(
            "library_search_wanted movie",
            capture(async |client| client.library().search_wanted(LibraryKind::Movie).await),
            expect(Method::PATCH, "/api/movies", &[("action", "search-wanted")]),
        ),
        row::<library::SetProfile>(
            "series_set_profile",
            capture(async |client| {
                client
                    .series()
                    .set_profile(
                        &const { [SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()] },
                        Some(ProfileId::new(5).unwrap()),
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/series",
                &[
                    ("seriesid", "1"),
                    ("profileid", "5"),
                    ("seriesid", "2"),
                    ("profileid", "5"),
                ],
            ),
        ),
        row::<library::ClearProfile>(
            "series_set_profile clear",
            capture(async |client| {
                client
                    .series()
                    .set_profile(&const { [SeriesId::new(1).unwrap()] }, None)
                    .await
            }),
            expect(
                Method::POST,
                "/api/series",
                &[("seriesid", "1"), ("profileid", "null")],
            ),
        ),
        row::<library::SetProfile>(
            "movies_set_profile",
            capture(async |client| {
                client
                    .movies()
                    .set_profile(
                        &const { [MovieId::new(1).unwrap(), MovieId::new(2).unwrap()] },
                        Some(ProfileId::new(5).unwrap()),
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/movies",
                &[
                    ("radarrid", "1"),
                    ("profileid", "5"),
                    ("radarrid", "2"),
                    ("profileid", "5"),
                ],
            ),
        ),
        row::<library::ClearProfile>(
            "movies_set_profile clear",
            capture(async |client| {
                client
                    .movies()
                    .set_profile(
                        &const { [MovieId::new(1).unwrap(), MovieId::new(2).unwrap()] },
                        None,
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/movies",
                &[
                    ("radarrid", "1"),
                    ("profileid", "null"),
                    ("radarrid", "2"),
                    ("profileid", "null"),
                ],
            ),
        ),
        row::<library::ListWanted>(
            "episodes_wanted with paging",
            capture(async |client| {
                client
                    .wanted()
                    .episodes(paging(Some(0), Some(5)), &[])
                    .await
            }),
            expect(
                Method::GET,
                "/api/episodes/wanted",
                &[("start", "0"), ("length", "5")],
            ),
        ),
        row::<library::ListWanted>(
            "episodes_wanted with ids",
            capture(async |client| {
                client
                    .wanted()
                    .episodes(
                        Paging::default(),
                        &const { [EpisodeId::new(10).unwrap(), EpisodeId::new(11).unwrap()] },
                    )
                    .await
            }),
            expect(
                Method::GET,
                "/api/episodes/wanted",
                &[("episodeid[]", "10"), ("episodeid[]", "11")],
            ),
        ),
        row::<library::ListWanted>(
            "movies_wanted with length",
            capture(async |client| client.wanted().movies(paging(None, Some(5)), &[]).await),
            expect(Method::GET, "/api/movies/wanted", &[("length", "5")]),
        ),
        row::<library::ListWanted>(
            "movies_wanted with paging and an id",
            capture(async |client| {
                client
                    .wanted()
                    .movies(
                        paging(Some(25), Some(25)),
                        &const { [MovieId::new(7).unwrap()] },
                    )
                    .await
            }),
            expect(
                Method::GET,
                "/api/movies/wanted",
                &[("start", "25"), ("length", "25"), ("radarrid[]", "7")],
            ),
        ),
        row::<history::ListHistory>(
            "episodes_history with paging",
            capture(async |client| {
                client
                    .history()
                    .episodes(paging(Some(0), Some(10)), None)
                    .await
            }),
            expect(
                Method::GET,
                "/api/episodes/history",
                &[("start", "0"), ("length", "10")],
            ),
        ),
        row::<history::ListHistory>(
            "episodes_history for one episode",
            capture(async |client| {
                client
                    .history()
                    .episodes(Paging::default(), Some(EpisodeId::new(42).unwrap()))
                    .await
            }),
            expect(Method::GET, "/api/episodes/history", &[("episodeid", "42")]),
        ),
        row::<history::ListHistory>(
            "movies_history for one movie",
            capture(async |client| {
                client
                    .history()
                    .movies(Paging::default(), Some(MovieId::new(7).unwrap()))
                    .await
            }),
            expect(Method::GET, "/api/movies/history", &[("radarrid", "7")]),
        ),
        row::<history::ListHistory>(
            "movies_history with paging",
            capture(async |client| {
                client
                    .history()
                    .movies(paging(Some(0), Some(10)), None)
                    .await
            }),
            expect(
                Method::GET,
                "/api/movies/history",
                &[("start", "0"), ("length", "10")],
            ),
        ),
        row::<history::GetHistoryStats>(
            "history_stats with no filter",
            capture(async |client| {
                client
                    .history()
                    .stats(&HistoryStatsOptions::default())
                    .await
            }),
            expect(Method::GET, "/api/history/stats", &[]),
        ),
        row::<history::GetHistoryStats>(
            "history_stats with a time frame and action",
            capture(async |client| {
                client
                    .history()
                    .stats(&HistoryStatsOptions {
                        time_frame: Some(HistoryTimeFrame::Week),
                        action: Some(HistoryAction::Download),
                        ..HistoryStatsOptions::default()
                    })
                    .await
            }),
            expect(
                Method::GET,
                "/api/history/stats",
                &[("timeFrame", "week"), ("action", "1")],
            ),
        ),
        row::<history::GetHistoryStats>(
            "history_stats with every filter",
            capture(async |client| {
                client
                    .history()
                    .stats(&HistoryStatsOptions {
                        time_frame: Some(HistoryTimeFrame::Year),
                        action: Some(HistoryAction::Upgrade),
                        provider: Some("opensubtitles".to_owned()),
                        language: Some("en".to_owned()),
                    })
                    .await
            }),
            expect(
                Method::GET,
                "/api/history/stats",
                &[
                    ("timeFrame", "year"),
                    ("action", "3"),
                    ("provider", "opensubtitles"),
                    ("language", "en"),
                ],
            ),
        ),
        row::<providers::SearchSubtitles>(
            "providers_search episode",
            capture(async |client| {
                client
                    .providers()
                    .search(MediaRef::Episode(EpisodeId::new(10).unwrap()))
                    .await
            }),
            expect(
                Method::GET,
                "/api/providers/episodes",
                &[("episodeid", "10")],
            ),
        ),
        row::<providers::SearchSubtitles>(
            "providers_search movie",
            capture(async |client| {
                client
                    .providers()
                    .search(MediaRef::Movie(MovieId::new(7).unwrap()))
                    .await
            }),
            expect(Method::GET, "/api/providers/movies", &[("radarrid", "7")]),
        ),
        row::<providers::GrabSubtitles>(
            "providers_grab episode",
            capture(async |client| {
                client
                    .providers()
                    .grab(
                        MediaTarget::Episode {
                            series: SeriesId::new(1).unwrap(),
                            episode: EpisodeId::new(10).unwrap(),
                        },
                        &provider_subtitle("opensubtitles", "opaque-blob"),
                        &ProviderGrabOptions {
                            flags: flags(false, true),
                            original_format: false,
                        },
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/providers/episodes",
                &[
                    ("seriesid", "1"),
                    ("episodeid", "10"),
                    ("hi", "True"),
                    ("forced", "False"),
                    ("original_format", "False"),
                    ("provider", "opensubtitles"),
                    ("subtitle", "opaque-blob"),
                ],
            ),
        ),
        row::<providers::GrabSubtitles>(
            "providers_grab movie",
            capture(async |client| {
                client
                    .providers()
                    .grab(
                        MediaTarget::Movie(MovieId::new(7).unwrap()),
                        &provider_subtitle("opensubtitles", "opaque-blob"),
                        &ProviderGrabOptions {
                            flags: flags(false, true),
                            original_format: true,
                        },
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/providers/movies",
                &[
                    ("radarrid", "7"),
                    ("hi", "True"),
                    ("forced", "False"),
                    ("original_format", "True"),
                    ("provider", "opensubtitles"),
                    ("subtitle", "opaque-blob"),
                ],
            ),
        ),
        row::<providers::ListProviders>(
            "providers_status",
            capture(async |client| client.providers().status().await),
            expect(Method::GET, "/api/providers", &[]),
        ),
        row::<providers::ListProviders>(
            "providers_in_history",
            capture(async |client| client.providers().in_history().await),
            expect(Method::GET, "/api/providers", &[("history", "true")]),
        ),
        row::<providers::ResetProviders>(
            "providers_reset",
            capture(async |client| client.providers().reset().await),
            expect(Method::POST, "/api/providers", &[("action", "reset")]),
        ),
        row::<subtitles::DownloadSubtitles>(
            "subtitles_download episode",
            capture(async |client| {
                client
                    .subtitles()
                    .download(
                        MediaTarget::Episode {
                            series: SeriesId::new(1).unwrap(),
                            episode: EpisodeId::new(10).unwrap(),
                        },
                        "en",
                        flags(false, false),
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/episodes/subtitles",
                &[
                    ("seriesid", "1"),
                    ("episodeid", "10"),
                    ("language", "en"),
                    ("forced", "False"),
                    ("hi", "False"),
                ],
            ),
        ),
        row::<subtitles::DownloadSubtitles>(
            "subtitles_download movie",
            capture(async |client| {
                client
                    .subtitles()
                    .download(
                        MediaTarget::Movie(MovieId::new(7).unwrap()),
                        "en",
                        flags(false, true),
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/movies/subtitles",
                &[
                    ("radarrid", "7"),
                    ("language", "en"),
                    ("forced", "False"),
                    ("hi", "True"),
                ],
            ),
        ),
        row::<subtitles::DeleteSubtitles>(
            "subtitles_delete episode",
            capture(async |client| {
                client
                    .subtitles()
                    .delete(
                        MediaTarget::Episode {
                            series: SeriesId::new(1).unwrap(),
                            episode: EpisodeId::new(42).unwrap(),
                        },
                        &SubtitleDeleteOptions {
                            language: "en".to_owned(),
                            flags: flags(false, false),
                            path: "/tv/bb/s01e01.en.srt".to_owned(),
                        },
                    )
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/episodes/subtitles",
                &[
                    ("seriesid", "1"),
                    ("episodeid", "42"),
                    ("language", "en"),
                    ("forced", "False"),
                    ("hi", "False"),
                    ("path", "/tv/bb/s01e01.en.srt"),
                ],
            ),
        ),
        row::<subtitles::DeleteSubtitles>(
            "subtitles_delete movie",
            capture(async |client| {
                client
                    .subtitles()
                    .delete(
                        MediaTarget::Movie(MovieId::new(7).unwrap()),
                        &SubtitleDeleteOptions {
                            language: "en".to_owned(),
                            flags: flags(true, false),
                            path: "/movies/arrival.en.srt".to_owned(),
                        },
                    )
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/movies/subtitles",
                &[
                    ("radarrid", "7"),
                    ("language", "en"),
                    ("forced", "True"),
                    ("hi", "False"),
                    ("path", "/movies/arrival.en.srt"),
                ],
            ),
        ),
        row::<subtitles::UploadSubtitles>(
            "subtitles_upload episode",
            capture(async |client| {
                client
                    .subtitles()
                    .upload(
                        MediaTarget::Episode {
                            series: SeriesId::new(1).unwrap(),
                            episode: EpisodeId::new(10).unwrap(),
                        },
                        "en",
                        flags(true, false),
                        upload(dir, "test.srt", b"Hello subtitle"),
                    )
                    .await
            }),
            expect_upload(
                "/api/episodes/subtitles",
                &[
                    ("seriesid", "1"),
                    ("episodeid", "10"),
                    ("language", "en"),
                    ("forced", "true"),
                    ("hi", "false"),
                ],
                "test.srt",
                b"Hello subtitle",
            ),
        ),
        row::<subtitles::UploadSubtitles>(
            "subtitles_upload movie",
            capture(async |client| {
                client
                    .subtitles()
                    .upload(
                        MediaTarget::Movie(MovieId::new(7).unwrap()),
                        "es",
                        flags(false, true),
                        upload(dir, "movie.ass", b"[Script Info]"),
                    )
                    .await
            }),
            expect_upload(
                "/api/movies/subtitles",
                &[
                    ("radarrid", "7"),
                    ("language", "es"),
                    ("forced", "false"),
                    ("hi", "true"),
                ],
                "movie.ass",
                b"[Script Info]",
            ),
        ),
        row::<subtitles::SyncSubtitles>(
            "subtitles_sync with defaults",
            capture(async |client| {
                client
                    .subtitles()
                    .sync(
                        MediaRef::Episode(EpisodeId::new(10).unwrap()),
                        "en",
                        "/tv/ep.en.srt",
                        &SubtitleSyncOptions::default(),
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "sync"),
                    ("language", "en"),
                    ("path", "/tv/ep.en.srt"),
                    ("type", "episode"),
                    ("id", "10"),
                    ("forced", "False"),
                    ("hi", "False"),
                ],
            ),
        ),
        row::<subtitles::SyncSubtitles>(
            "subtitles_sync with gss and a reference",
            capture(async |client| {
                client
                    .subtitles()
                    .sync(
                        MediaRef::Episode(EpisodeId::new(10).unwrap()),
                        "en",
                        "/tv/ep.en.srt",
                        &gss_and_reference,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "sync"),
                    ("language", "en"),
                    ("path", "/tv/ep.en.srt"),
                    ("type", "episode"),
                    ("id", "10"),
                    ("forced", "False"),
                    ("hi", "False"),
                    ("reference", "a:0"),
                    ("gss", "True"),
                ],
            ),
        ),
        row::<subtitles::SyncSubtitles>(
            "subtitles_sync with explicit false and quality options",
            capture(async |client| {
                client
                    .subtitles()
                    .sync(
                        MediaRef::Movie(MovieId::new(7).unwrap()),
                        "en",
                        "/movies/x.en.srt",
                        &explicit_false_and_quality,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "sync"),
                    ("language", "en"),
                    ("path", "/movies/x.en.srt"),
                    ("type", "movie"),
                    ("id", "7"),
                    ("forced", "False"),
                    ("hi", "False"),
                    ("max_offset_seconds", "60"),
                    ("no_fix_framerate", "False"),
                    ("gss", "False"),
                    ("quality_min_score", "0.5"),
                    ("quality_max_offset_seconds", "30"),
                    ("quality_max_framerate_deviation", "0.25"),
                ],
            ),
        ),
        row::<subtitles::SyncSubtitles>(
            "subtitles_sync forced and hearing-impaired",
            capture(async |client| {
                client
                    .subtitles()
                    .sync(
                        MediaRef::Movie(MovieId::new(7).unwrap()),
                        "en",
                        "/movies/x.en.srt",
                        &forced_hi_sync,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "sync"),
                    ("language", "en"),
                    ("path", "/movies/x.en.srt"),
                    ("type", "movie"),
                    ("id", "7"),
                    ("forced", "True"),
                    ("hi", "True"),
                    ("no_fix_framerate", "True"),
                ],
            ),
        ),
        row::<subtitles::TranslateSubtitles>(
            "subtitles_translate from a path",
            capture(async |client| {
                client
                    .subtitles()
                    .translate(
                        MediaRef::Episode(EpisodeId::new(10).unwrap()),
                        "es",
                        &TranslateSource::Path("/tv/ep.en.srt".to_string()),
                        &plain_translate,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "translate"),
                    ("language", "es"),
                    ("path", "/tv/ep.en.srt"),
                    ("type", "episode"),
                    ("id", "10"),
                    ("forced", "False"),
                    ("hi", "False"),
                    ("original_format", "False"),
                ],
            ),
        ),
        row::<subtitles::TranslateSubtitles>(
            "subtitles_translate from an embedded track",
            capture(async |client| {
                client
                    .subtitles()
                    .translate(
                        MediaRef::Movie(MovieId::new(7).unwrap()),
                        "fr",
                        &TranslateSource::Embedded { subtitles_id: 42 },
                        &hi_original_translate,
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "translate"),
                    ("language", "fr"),
                    ("subtitles_id", "42"),
                    ("type", "movie"),
                    ("id", "7"),
                    ("forced", "False"),
                    ("hi", "True"),
                    ("original_format", "True"),
                ],
            ),
        ),
        row::<subtitles::ExtractSubtitles>(
            "subtitles_extract for an episode",
            capture(async |client| {
                client
                    .subtitles()
                    .extract(MediaRef::Episode(EpisodeId::new(10).unwrap()), 42, "es")
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "extract"),
                    ("language", "es"),
                    ("subtitles_id", "42"),
                    ("type", "episode"),
                    ("id", "10"),
                ],
            ),
        ),
        row::<subtitles::ExtractSubtitles>(
            "subtitles_extract for a movie",
            capture(async |client| {
                client
                    .subtitles()
                    .extract(MediaRef::Movie(MovieId::new(7).unwrap()), 5, "en")
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "extract"),
                    ("language", "en"),
                    ("subtitles_id", "5"),
                    ("type", "movie"),
                    ("id", "7"),
                ],
            ),
        ),
        row::<subtitles::ApplySubtitlesMod>(
            "subtitles_mod",
            capture(async |client| {
                client
                    .subtitles()
                    .apply_mod(
                        MediaRef::Episode(EpisodeId::new(10).unwrap()),
                        &mod_options("remove_HI", "en", "/tv/ep.en.srt"),
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "remove_HI"),
                    ("language", "en"),
                    ("path", "/tv/ep.en.srt"),
                    ("type", "episode"),
                    ("id", "10"),
                ],
            ),
        ),
        row::<subtitles::ApplySubtitlesMod>(
            "subtitles_mod for a movie",
            capture(async |client| {
                client
                    .subtitles()
                    .apply_mod(
                        MediaRef::Movie(MovieId::new(7).unwrap()),
                        &mod_options("remove_HI", "en", "/movies/x.en.srt"),
                    )
                    .await
            }),
            expect(
                Method::PATCH,
                "/api/subtitles",
                &[
                    ("action", "remove_HI"),
                    ("language", "en"),
                    ("path", "/movies/x.en.srt"),
                    ("type", "movie"),
                    ("id", "7"),
                ],
            ),
        ),
        row::<subtitles::ListMediaTracks>(
            "subtitles_tracks for an episode",
            capture(async |client| {
                client
                    .subtitles()
                    .tracks(
                        "/tv/ep.en.srt",
                        Some(MediaRef::Episode(EpisodeId::new(10).unwrap())),
                    )
                    .await
            }),
            expect(
                Method::GET,
                "/api/subtitles",
                &[
                    ("subtitlesPath", "/tv/ep.en.srt"),
                    ("sonarrEpisodeId", "10"),
                ],
            ),
        ),
        row::<subtitles::ListMediaTracks>(
            "subtitles_tracks for a movie",
            capture(async |client| {
                client
                    .subtitles()
                    .tracks(
                        "/movies/x.en.srt",
                        Some(MediaRef::Movie(MovieId::new(7).unwrap())),
                    )
                    .await
            }),
            expect(
                Method::GET,
                "/api/subtitles",
                &[
                    ("subtitlesPath", "/movies/x.en.srt"),
                    ("radarrMovieId", "7"),
                ],
            ),
        ),
        row::<subtitles::GuessSubtitlesInfo>(
            "subtitles_info",
            capture(async |client| {
                client
                    .subtitles()
                    .info(&[
                        "Show.S01E02.en.srt".to_string(),
                        "Movie.2016.es.srt".to_string(),
                    ])
                    .await
            }),
            expect(
                Method::GET,
                "/api/subtitles/info",
                &[
                    ("filenames[]", "Show.S01E02.en.srt"),
                    ("filenames[]", "Movie.2016.es.srt"),
                ],
            ),
        ),
        row::<subtitles::GuessSubtitlesInfo>(
            "subtitles_info with borrowed filenames",
            capture(async |client| {
                client
                    .subtitles()
                    .info(["Show.S01E02.en.srt", "Movie.2016.es.srt"])
                    .await
            }),
            expect(
                Method::GET,
                "/api/subtitles/info",
                &[
                    ("filenames[]", "Show.S01E02.en.srt"),
                    ("filenames[]", "Movie.2016.es.srt"),
                ],
            ),
        ),
        row::<subtitles::ListSubtitlesCues>(
            "subtitles_contents",
            capture(async |client| client.subtitles().contents("/tv/ep.en.srt").await),
            expect(
                Method::GET,
                "/api/subtitles/contents",
                &[("subtitlePath", "/tv/ep.en.srt")],
            ),
        ),
        row::<subtitles::ListSubtitlesCues>(
            "subtitles_contents_window",
            capture(async |client| {
                client
                    .subtitles()
                    .contents_window("/tv/ep.en.srt", 200, 100)
                    .await
            }),
            expect(
                Method::GET,
                "/api/subtitles/contents",
                &[("subtitlePath", "/tv/ep.en.srt")],
            ),
        ),
        row::<blacklist::ListBlacklist>(
            "episodes_blacklist with paging",
            capture(async |client| client.blacklist().episodes(paging(Some(0), Some(10))).await),
            expect(
                Method::GET,
                "/api/episodes/blacklist",
                &[("start", "0"), ("length", "10")],
            ),
        ),
        row::<blacklist::ListBlacklist>(
            "movies_blacklist without paging",
            capture(async |client| client.blacklist().movies(Paging::default()).await),
            expect(Method::GET, "/api/movies/blacklist", &[]),
        ),
        row::<blacklist::AddBlacklist>(
            "blacklist_add episode",
            capture(async |client| {
                client
                    .blacklist()
                    .add(
                        MediaTarget::Episode {
                            series: SeriesId::new(1).unwrap(),
                            episode: EpisodeId::new(42).unwrap(),
                        },
                        &provider_subtitle("opensubtitles", "abc"),
                        &BlacklistAddOptions {
                            language: "en".to_owned(),
                            subtitles_path: "/tv/bb/s01e01.en.srt".to_owned(),
                        },
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/episodes/blacklist",
                &[
                    ("seriesid", "1"),
                    ("episodeid", "42"),
                    ("provider", "opensubtitles"),
                    ("subs_id", "abc"),
                    ("language", "en"),
                    ("subtitles_path", "/tv/bb/s01e01.en.srt"),
                ],
            ),
        ),
        row::<blacklist::AddBlacklist>(
            "blacklist_add movie",
            capture(async |client| {
                client
                    .blacklist()
                    .add(
                        MediaTarget::Movie(MovieId::new(7).unwrap()),
                        &provider_subtitle("opensubtitles", "abc"),
                        &BlacklistAddOptions {
                            language: "en".to_owned(),
                            subtitles_path: "/movies/arrival.en.srt".to_owned(),
                        },
                    )
                    .await
            }),
            expect(
                Method::POST,
                "/api/movies/blacklist",
                &[
                    ("radarrid", "7"),
                    ("provider", "opensubtitles"),
                    ("subs_id", "abc"),
                    ("language", "en"),
                    ("subtitles_path", "/movies/arrival.en.srt"),
                ],
            ),
        ),
        row::<blacklist::DeleteBlacklist>(
            "blacklist_delete episode all ignores provider and subs_id",
            capture(async |client| {
                client
                    .blacklist()
                    .delete(
                        MediaKind::Episode,
                        &blacklist(true, Some("opensubtitles"), Some("abc")),
                    )
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/episodes/blacklist",
                &[("all", "true")],
            ),
        ),
        row::<blacklist::DeleteBlacklist>(
            "blacklist_delete episode one",
            capture(async |client| {
                client
                    .blacklist()
                    .delete(
                        MediaKind::Episode,
                        &blacklist(false, Some("opensubtitles"), Some("abc")),
                    )
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/episodes/blacklist",
                &[("provider", "opensubtitles"), ("subs_id", "abc")],
            ),
        ),
        row::<blacklist::DeleteBlacklist>(
            "blacklist_delete movie all",
            capture(async |client| {
                client
                    .blacklist()
                    .delete(MediaKind::Movie, &blacklist(true, None, None))
                    .await
            }),
            expect(Method::DELETE, "/api/movies/blacklist", &[("all", "true")]),
        ),
        row::<blacklist::DeleteBlacklist>(
            "blacklist_delete movie one",
            capture(async |client| {
                client
                    .blacklist()
                    .delete(
                        MediaKind::Movie,
                        &blacklist(false, Some("opensubtitles"), Some("xyz")),
                    )
                    .await
            }),
            expect(
                Method::DELETE,
                "/api/movies/blacklist",
                &[("provider", "opensubtitles"), ("subs_id", "xyz")],
            ),
        ),
    ]
}

#[test]
fn every_operation_sends_its_exact_request() {
    for (case, _, actual, expected) in request_table() {
        assert_eq!(actual, expected, "{case}");
    }
}

#[test]
fn the_request_table_covers_every_operation() {
    let reached: BTreeSet<&str> = request_table()
        .into_iter()
        .map(|(_, operation, ..)| operation)
        .collect();
    assert_eq!(reached, names());
}

/// Each operation whose request carries a body, with the form field its one
/// multipart part goes in. Bazarr takes every other argument in the query.
fn bodies() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([(subtitles::UploadSubtitles::SPEC.name, "file")])
}

/// A body appearing on an operation that should send none, or missing or
/// misnamed on one that should, fails here even when its row was written to
/// match.
#[test]
fn every_operation_sends_the_body_its_kind_takes() {
    let bodies = bodies();
    let mut with_body = BTreeSet::new();
    for (case, operation, actual, _) in request_table() {
        match (&actual.body, bodies.get(operation)) {
            (RecordedBody::None, None) => {}
            (
                RecordedBody::Multipart {
                    field,
                    filename,
                    bytes,
                },
                Some(expected),
            ) => {
                assert_eq!(field, expected, "{case}");
                assert!(!filename.is_empty(), "{case}");
                assert!(!bytes.is_empty(), "{case}");
                with_body.insert(operation);
            }
            (body, expected) => panic!("{case}: sent {body:?}, expected a body in {expected:?}"),
        }
    }
    assert_eq!(with_body, bodies.keys().copied().collect());
}
