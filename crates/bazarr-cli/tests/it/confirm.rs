//! Confirmation-gate tests run the CLI in-process against an in-memory Bazarr.
//!
//! The injected empty stdin is never a terminal here.
//! Without `--yes` a destructive command must fail closed and send nothing;
//! with `--yes` (or `-y`) it sends its request. Non-destructive
//! writes never need the flag.
//!
//! The shared harness lives in `common`; see `tests/it/common.rs`.

use crate::gate_tests::gate_tests;
use bazarr_catalog::ops::{blacklist, library, subtitles, system};
use bazarr_catalog::{Operation, Visitor, visit};
use bazarr_core::testing::request_of;
use bazarr_core::{
    BazarrClient, models::BlacklistAddOptions, models::BlacklistSelector, models::EpisodeId,
    models::JobAction, models::JobId, models::JobQueue, models::MediaKind, models::MediaRef,
    models::MediaTarget, models::MovieId, models::ProfileId, models::ProviderSubtitle,
    models::SeriesId, models::SubtitleDeleteOptions, models::SubtitleFlags,
    models::SubtitleModOptions, models::SubtitleSyncOptions, models::SubtitleTranslateOptions,
    models::TranslateSource,
};

use std::collections::HashSet;

use crate::common::{MemoryBazarr, assert_write};
use predicates::prelude::{Predicate, PredicateBooleanExt};
use predicates::str::contains;
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;

/// One destructive invocation and the request it sends once confirmed.
struct Case {
    /// The catalogue name of the operation the command performs.
    operation: &'static str,
    /// Arguments after the global flags, without `--yes`.
    args: &'static [&'static str],
    /// What the gate names in its messages.
    description: &'static str,
    core: for<'a> fn(&'a BazarrClient) -> Pin<Box<dyn Future<Output = ()> + 'a>>,
    /// The receipt the command prints as JSON once the request succeeds.
    receipt: fn() -> Value,
    /// The receipt line the command prints as a table.
    line: &'static str,
}

/// Runs `case` without `--yes` against a mock with no routes, and asserts it
/// exits 2 with the fail-closed message and sends no request.
async fn assert_fails_closed(case: &Case) {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", case.args).await;
    assert_eq!(
        run.usage_error(),
        format!(
            "bazarr: {} is destructive; pass --yes to run it non-interactively\n",
            case.description
        )
    );
    bazarr.assert_no_request();
}

/// Runs `case` with `flag` appended and asserts it sends its request and
/// prints its confirmation.
async fn assert_proceeds_with(flag: &str, case: &Case) {
    let mut args = case.args.to_vec();
    args.push(flag);
    let expected = request_of(async |c| (case.core)(c).await).await;
    assert_write(expected, &args, &(case.receipt)(), case.line).await;
}

const EPISODES_DELETE_SUBTITLES: Case = Case {
    operation: subtitles::DeleteSubtitles::SPEC.name,
    args: &[
        "episodes",
        "subtitles",
        "delete",
        "--series-id",
        "1",
        "10",
        "--language",
        "en",
        "--path",
        "/tv/ep.en.srt",
    ],
    description: "delete subtitles /tv/ep.en.srt of episode 10",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .subtitles()
                .delete(
                    MediaTarget::Episode {
                        series: const { SeriesId::new(1).unwrap() },
                        episode: const { EpisodeId::new(10).unwrap() },
                    },
                    &SubtitleDeleteOptions {
                        language: "en".to_owned(),
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        path: "/tv/ep.en.srt".to_owned(),
                    },
                )
                .await;
        })
    },
    receipt: || json!({"operation": "delete_subtitles", "episodeIds": [10], "count": 1, "queued": false}),
    line: "Done delete_subtitles for episode 10",
};

const MOVIES_DELETE_SUBTITLES: Case = Case {
    operation: subtitles::DeleteSubtitles::SPEC.name,
    args: &[
        "movies",
        "subtitles",
        "delete",
        "3",
        "--language",
        "en",
        "--path",
        "/movies/Arrival.en.srt",
    ],
    description: "delete subtitles /movies/Arrival.en.srt of movie 3",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .subtitles()
                .delete(
                    MediaTarget::Movie(const { MovieId::new(3).unwrap() }),
                    &SubtitleDeleteOptions {
                        language: "en".to_owned(),
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        path: "/movies/Arrival.en.srt".to_owned(),
                    },
                )
                .await;
        })
    },
    receipt: || json!({"operation": "delete_subtitles", "movieIds": [3], "count": 1, "queued": false}),
    line: "Done delete_subtitles for movie 3",
};

const EPISODES_BLACKLIST_ADD: Case = Case {
    operation: blacklist::AddBlacklist::SPEC.name,
    args: &[
        "episodes",
        "blacklist",
        "add",
        "--series-id",
        "1",
        "42",
        "--provider",
        "opensubtitles",
        "--subs-id",
        "abc",
        "--language",
        "en",
        "--path",
        "/tv/bb/s01e01.en.srt",
    ],
    description: "blacklist and delete subtitles /tv/bb/s01e01.en.srt of episode 42",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .add(
                    MediaTarget::Episode {
                        series: const { SeriesId::new(1).unwrap() },
                        episode: const { EpisodeId::new(42).unwrap() },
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
                .await;
        })
    },
    receipt: || json!({"operation": "add_blacklist", "episodeIds": [42], "count": 1, "queued": false}),
    line: "Done add_blacklist for episode 42",
};

const MOVIES_BLACKLIST_ADD: Case = Case {
    operation: blacklist::AddBlacklist::SPEC.name,
    args: &[
        "movies",
        "blacklist",
        "add",
        "3",
        "--provider",
        "subdl",
        "--subs-id",
        "xyz",
        "--language",
        "fr",
        "--path",
        "/movies/Arrival.fr.srt",
    ],
    description: "blacklist and delete subtitles /movies/Arrival.fr.srt of movie 3",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .add(
                    MediaTarget::Movie(const { MovieId::new(3).unwrap() }),
                    &ProviderSubtitle {
                        provider: "subdl".to_owned(),
                        subs_id: "xyz".to_owned(),
                    },
                    &BlacklistAddOptions {
                        language: "fr".to_owned(),
                        subtitles_path: "/movies/Arrival.fr.srt".to_owned(),
                    },
                )
                .await;
        })
    },
    receipt: || json!({"operation": "add_blacklist", "movieIds": [3], "count": 1, "queued": false}),
    line: "Done add_blacklist for movie 3",
};

const EPISODES_BLACKLIST_DELETE_ALL: Case = Case {
    operation: blacklist::DeleteBlacklist::SPEC.name,
    args: &["episodes", "blacklist", "delete", "--all"],
    description: "delete the entire episode blacklist",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .delete(MediaKind::Episode, &BlacklistSelector::All)
                .await;
        })
    },
    receipt: || json!({"operation": "delete_blacklist", "count": 0, "queued": false}),
    line: "Done delete_blacklist",
};

const EPISODES_BLACKLIST_DELETE_ENTRY: Case = Case {
    operation: blacklist::DeleteBlacklist::SPEC.name,
    args: &[
        "episodes",
        "blacklist",
        "delete",
        "--provider",
        "opensubtitles",
        "--subs-id",
        "abc",
    ],
    description: "delete the episode blacklist entry abc from opensubtitles",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .delete(
                    MediaKind::Episode,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "opensubtitles".to_owned(),
                        subs_id: "abc".to_owned(),
                    }),
                )
                .await;
        })
    },
    receipt: || json!({"operation": "delete_blacklist", "subtitleIds": ["abc"], "count": 1, "queued": false}),
    line: "Done delete_blacklist for subtitle abc",
};

const MOVIES_BLACKLIST_DELETE_ALL: Case = Case {
    operation: blacklist::DeleteBlacklist::SPEC.name,
    args: &["movies", "blacklist", "delete", "--all"],
    description: "delete the entire movie blacklist",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .delete(MediaKind::Movie, &BlacklistSelector::All)
                .await;
        })
    },
    receipt: || json!({"operation": "delete_blacklist", "count": 0, "queued": false}),
    line: "Done delete_blacklist",
};

const MOVIES_BLACKLIST_DELETE_ENTRY: Case = Case {
    operation: blacklist::DeleteBlacklist::SPEC.name,
    args: &[
        "movies",
        "blacklist",
        "delete",
        "--provider",
        "subdl",
        "--subs-id",
        "xyz",
    ],
    description: "delete the movie blacklist entry xyz from subdl",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .blacklist()
                .delete(
                    MediaKind::Movie,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "subdl".to_owned(),
                        subs_id: "xyz".to_owned(),
                    }),
                )
                .await;
        })
    },
    receipt: || json!({"operation": "delete_blacklist", "subtitleIds": ["xyz"], "count": 1, "queued": false}),
    line: "Done delete_blacklist for subtitle xyz",
};

const SUBTITLES_SYNC: Case = Case {
    operation: subtitles::SyncSubtitles::SPEC.name,
    args: &[
        "subtitles",
        "sync",
        "--type",
        "episode",
        "--id",
        "10",
        "--language",
        "en",
        "--path",
        "/tv/ep.en.srt",
    ],
    description: "sync subtitles /tv/ep.en.srt in place",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .subtitles()
                .sync(
                    MediaRef::Episode(const { EpisodeId::new(10).unwrap() }),
                    "en",
                    "/tv/ep.en.srt",
                    &SubtitleSyncOptions {
                        flags: SubtitleFlags {
                            forced: false,
                            hi: false,
                        },
                        ..Default::default()
                    },
                )
                .await;
        })
    },
    receipt: || json!({"operation": "sync_subtitles", "episodeIds": [10], "count": 1, "queued": true}),
    line: "Queued sync_subtitles for episode 10",
};

const SUBTITLES_APPLY_MOD: Case = Case {
    operation: subtitles::ApplySubtitlesMod::SPEC.name,
    args: &[
        "subtitles",
        "apply-mod",
        "remove_HI",
        "--type",
        "movie",
        "--id",
        "3",
        "--language",
        "en",
        "--path",
        "/movies/Arrival.en.srt",
    ],
    description: "apply mod remove_HI to subtitles /movies/Arrival.en.srt in place",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .subtitles()
                .apply_mod(
                    MediaRef::Movie(const { MovieId::new(3).unwrap() }),
                    &SubtitleModOptions {
                        mod_name: "remove_HI".parse().unwrap(),
                        language: "en".to_owned(),
                        path: "/movies/Arrival.en.srt".to_owned(),
                    },
                )
                .await;
        })
    },
    receipt: || json!({"operation": "apply_subtitles_mod", "movieIds": [3], "count": 1, "queued": false}),
    line: "Done apply_subtitles_mod for movie 3",
};

const SYSTEM_TASKS_RUN: Case = Case {
    operation: system::RunSystemTask::SPEC.name,
    args: &["system", "tasks", "run", "update_series"],
    description: "run system task update_series",
    core: |c| {
        Box::pin(async move {
            let _result = c.tasks().run("update_series").await;
        })
    },
    receipt: || json!({"operation": "run_system_task", "taskIds": ["update_series"], "count": 1, "queued": true}),
    line: "Queued run_system_task for task update_series",
};

const SYSTEM_LOGS_CLEAR: Case = Case {
    operation: system::ClearSystemLogs::SPEC.name,
    args: &["system", "logs", "clear"],
    description: "clear the Bazarr log",
    core: |c| {
        Box::pin(async move {
            let _result = c.logs().clear().await;
        })
    },
    receipt: || json!({"operation": "clear_system_logs", "count": 0, "queued": false}),
    line: "Done clear_system_logs",
};

const SYSTEM_JOBS_EMPTY: Case = Case {
    operation: system::EmptySystemJobQueue::SPEC.name,
    args: &["system", "jobs", "empty", "failed"],
    description: "empty the failed jobs queue",
    core: |c| {
        Box::pin(async move {
            let _result = c.jobs().empty(JobQueue::Failed).await;
        })
    },
    receipt: || json!({"operation": "empty_system_job_queue", "queueNames": ["failed"], "count": 1, "queued": false}),
    line: "Done empty_system_job_queue for queue failed",
};

const SYSTEM_JOBS_DELETE: Case = Case {
    operation: system::DeleteSystemJob::SPEC.name,
    args: &["system", "jobs", "delete", "42"],
    description: "delete job 42",
    core: |c| {
        Box::pin(async move {
            let _result = c.jobs().delete(const { JobId::new(42).unwrap() }).await;
        })
    },
    receipt: || json!({"operation": "delete_system_job", "jobIds": [42], "count": 1, "queued": false}),
    line: "Done delete_system_job for job 42",
};

const SYSTEM_BACKUPS_DELETE: Case = Case {
    operation: system::DeleteSystemBackup::SPEC.name,
    args: &[
        "system",
        "backups",
        "delete",
        "bazarr_backup_v1.6.2.2026.10.20.zip",
    ],
    description: "delete backup bazarr_backup_v1.6.2.2026.10.20.zip",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .backups()
                .delete("bazarr_backup_v1.6.2.2026.10.20.zip")
                .await;
        })
    },
    receipt: || json!({"operation": "delete_system_backup", "backupNames": ["bazarr_backup_v1.6.2.2026.10.20.zip"], "count": 1, "queued": false}),
    line: "Done delete_system_backup for backup bazarr_backup_v1.6.2.2026.10.20.zip",
};

const SERIES_CLEAR_PROFILE: Case = Case {
    operation: library::ClearProfile::SPEC.name,
    args: &["series", "clear-profile", "5", "6"],
    description: "clear the language profile of series 5, 6",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .series()
                .set_profile(
                    &const { [SeriesId::new(5).unwrap(), SeriesId::new(6).unwrap()] },
                    None,
                )
                .await;
        })
    },
    receipt: || json!({"operation": "clear_profile", "seriesIds": [5, 6], "count": 2, "queued": false}),
    line: "Done clear_profile for series 5, 6",
};

const MOVIES_CLEAR_PROFILE: Case = Case {
    operation: library::ClearProfile::SPEC.name,
    args: &["movies", "clear-profile", "3"],
    description: "clear the language profile of movie 3",
    core: |c| {
        Box::pin(async move {
            let _result = c
                .movies()
                .set_profile(&const { [MovieId::new(3).unwrap()] }, None)
                .await;
        })
    },
    receipt: || json!({"operation": "clear_profile", "movieIds": [3], "count": 1, "queued": false}),
    line: "Done clear_profile for movie 3",
};

/// Every destructive invocation above.
const CASES: [&Case; 17] = [
    &EPISODES_DELETE_SUBTITLES,
    &MOVIES_DELETE_SUBTITLES,
    &EPISODES_BLACKLIST_ADD,
    &MOVIES_BLACKLIST_ADD,
    &EPISODES_BLACKLIST_DELETE_ALL,
    &EPISODES_BLACKLIST_DELETE_ENTRY,
    &MOVIES_BLACKLIST_DELETE_ALL,
    &MOVIES_BLACKLIST_DELETE_ENTRY,
    &SUBTITLES_SYNC,
    &SUBTITLES_APPLY_MOD,
    &SYSTEM_TASKS_RUN,
    &SYSTEM_LOGS_CLEAR,
    &SYSTEM_JOBS_EMPTY,
    &SYSTEM_JOBS_DELETE,
    &SYSTEM_BACKUPS_DELETE,
    &SERIES_CLEAR_PROFILE,
    &MOVIES_CLEAR_PROFILE,
];

/// The gate prompts because the catalogue says an operation is destructive,
/// so the cases must cover exactly the catalogue's destructive operations.
#[test]
fn cases_cover_exactly_the_destructive_operations() {
    struct Destructive(HashSet<&'static str>);
    impl Visitor for Destructive {
        fn operation<O: Operation>(&mut self) {
            if O::SPEC.policy.destructive == Some(true) {
                self.0.insert(O::SPEC.name);
            }
        }
    }
    let mut destructive = Destructive(HashSet::new());
    visit(&mut destructive);
    let covered: HashSet<&str> = CASES.iter().map(|case| case.operation).collect();
    assert_eq!(covered, destructive.0);
}

gate_tests! {
    episodes_delete_subtitles => EPISODES_DELETE_SUBTITLES,
    movies_delete_subtitles => MOVIES_DELETE_SUBTITLES,
    episodes_blacklist_add => EPISODES_BLACKLIST_ADD,
    movies_blacklist_add => MOVIES_BLACKLIST_ADD,
    episodes_blacklist_delete_all => EPISODES_BLACKLIST_DELETE_ALL,
    episodes_blacklist_delete_entry => EPISODES_BLACKLIST_DELETE_ENTRY,
    movies_blacklist_delete_all => MOVIES_BLACKLIST_DELETE_ALL,
    movies_blacklist_delete_entry => MOVIES_BLACKLIST_DELETE_ENTRY,
    subtitles_sync => SUBTITLES_SYNC,
    subtitles_apply_mod => SUBTITLES_APPLY_MOD,
    system_tasks_run => SYSTEM_TASKS_RUN,
    system_logs_clear => SYSTEM_LOGS_CLEAR,
    system_jobs_empty => SYSTEM_JOBS_EMPTY,
    system_jobs_delete => SYSTEM_JOBS_DELETE,
    system_backups_delete => SYSTEM_BACKUPS_DELETE,
    series_clear_profile => SERIES_CLEAR_PROFILE,
    movies_clear_profile => MOVIES_CLEAR_PROFILE,
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_delete_sends_with_short_y() {
    assert_proceeds_with("-y", &SYSTEM_JOBS_DELETE).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn yes_is_accepted_before_the_subcommand() {
    let mut args = vec!["--yes"];
    args.extend_from_slice(SYSTEM_LOGS_CLEAR.args);
    let expected = request_of(async |c| (SYSTEM_LOGS_CLEAR.core)(c).await).await;
    assert_write(
        expected,
        &args,
        &(SYSTEM_LOGS_CLEAR.receipt)(),
        SYSTEM_LOGS_CLEAR.line,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn series_set_profile_sends_without_yes() {
    let expected = request_of(async |c| {
        c.series()
            .set_profile(
                &const { [SeriesId::new(5).unwrap()] },
                Some(ProfileId::new(2).unwrap()),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["series", "set-profile", "5", "--profile-id", "2"],
        &json!({"operation": "set_profile", "seriesIds": [5], "count": 1, "queued": false}),
        "Done set_profile for series 5",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_set_profile_sends_without_yes() {
    let expected = request_of(async |c| {
        c.movies()
            .set_profile(
                &const { [MovieId::new(3).unwrap()] },
                Some(ProfileId::new(1).unwrap()),
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &["movies", "set-profile", "3", "--profile-id", "1"],
        &json!({"operation": "set_profile", "movieIds": [3], "count": 1, "queued": false}),
        "Done set_profile for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_extract_sends_without_yes() {
    let expected = request_of(async |c| {
        c.subtitles()
            .extract(MediaRef::Movie(MovieId::new(3).unwrap()), 42, "en")
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "extract",
            "--type",
            "movie",
            "--id",
            "3",
            "--subtitles-id",
            "42",
            "--language",
            "en",
        ],
        &json!({"operation": "extract_subtitles", "movieIds": [3], "count": 1, "queued": true}),
        "Queued extract_subtitles for movie 3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_out_of_range_ratio_fails_validation_before_the_gate() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "sync",
                "--type",
                "movie",
                "--id",
                "3",
                "--language",
                "en",
                "--path",
                "/movies/Arrival.en.srt",
                "--quality-max-framerate-deviation",
                "-0.1",
            ],
        )
        .await;
    assert!(run.usage_error().starts_with(
        "error: invalid quality_max_framerate_deviation: must be between 0.0 and 1.0, got -0.1\n"
    ));
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_sends_without_yes() {
    let expected = request_of(async |c| {
        c.subtitles()
            .translate(
                MediaRef::Episode(EpisodeId::new(10).unwrap()),
                "es",
                &TranslateSource::Path("/tv/ep.en.srt".to_owned()),
                &SubtitleTranslateOptions {
                    flags: SubtitleFlags {
                        forced: false,
                        hi: false,
                    },
                    original_format: false,
                },
            )
            .await
    })
    .await;
    assert_write(
        expected,
        &[
            "subtitles",
            "translate",
            "--type",
            "episode",
            "--id",
            "10",
            "--language",
            "es",
            "--path",
            "/tv/ep.en.srt",
        ],
        &json!({"operation": "translate_subtitles", "episodeIds": [10], "count": 1, "queued": true}), "Queued translate_subtitles for episode 10",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_force_start_sends_without_yes() {
    let expected = request_of(async |c| {
        c.jobs()
            .control(JobId::new(42).unwrap(), JobAction::ForceStart)
            .await
    })
    .await;
    assert_write(
        expected,
        &["system", "jobs", "force-start", "42"],
        &json!({"operation": "control_system_job", "jobIds": [42], "count": 1, "queued": false}),
        "Done control_system_job for job 42",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn blacklist_delete_without_selector_fails_validation_before_the_gate() {
    for kind in ["episodes", "movies"] {
        let bazarr = MemoryBazarr::new();
        let run = bazarr.run("table", &[kind, "blacklist", "delete"]).await;
        assert!(run.usage_error().starts_with(
            "error: invalid selector: specify either all, or both a provider and a subtitle id\n"
        ));
        bazarr.assert_no_request();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn blacklist_delete_partial_selector_fails_validation_without_mentioning_yes() {
    for kind in ["episodes", "movies"] {
        let bazarr = MemoryBazarr::new();
        let run = bazarr
            .run(
                "table",
                &[kind, "blacklist", "delete", "--provider", "opensubtitles"],
            )
            .await;
        run.assert_code(2);
        assert_eq!(run.stdout, "");
        assert!(contains("the following required arguments were not provided").eval(&run.stderr));
        assert!(contains("--subs-id").eval(&run.stderr));
        assert!(contains("--yes").not().eval(&run.stderr));
        bazarr.assert_no_request();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn top_level_help_lists_yes() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", &["--help"]).await;
    assert!(contains("-y, --yes").eval(run.success()));
}

#[tokio::test(flavor = "multi_thread")]
async fn destructive_command_help_says_yes_skips_confirmation() {
    let commands: [&[&str]; 15] = [
        &["episodes", "subtitles", "delete"],
        &["movies", "subtitles", "delete"],
        &["episodes", "blacklist", "add"],
        &["movies", "blacklist", "add"],
        &["episodes", "blacklist", "delete"],
        &["movies", "blacklist", "delete"],
        &["subtitles", "sync"],
        &["subtitles", "apply-mod"],
        &["system", "tasks", "run"],
        &["system", "logs", "clear"],
        &["system", "jobs", "empty"],
        &["system", "jobs", "delete"],
        &["system", "backups", "delete"],
        &["series", "clear-profile"],
        &["movies", "clear-profile"],
    ];
    for command in commands {
        let bazarr = MemoryBazarr::new();
        let mut args = command.to_vec();
        args.push("--help");
        let run = bazarr.run("table", &args).await;
        assert!(
            contains("Asks for confirmation before sending; `--yes` skips it.").eval(run.success())
        );
    }
}
