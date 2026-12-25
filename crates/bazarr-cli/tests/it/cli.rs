//! CLI behavior and process-level smoke tests.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, request_of};
use bazarr_core::{
    models::BlacklistSelector, models::JobId, models::MediaKind, models::MovieId,
    models::ProfileId, models::ProviderSubtitle, models::SeriesId,
};

use crate::common::{MemoryBazarr, UNREACHABLE, command, empty_config, spawn, std_command};

use predicates::prelude::{Predicate, PredicateBooleanExt};
use predicates::str::{contains, starts_with};

#[test]
fn completions_generates_static_script() {
    command("bazarr")
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("bazarr"));
}

#[test]
fn dynamic_completion_registration() {
    // With COMPLETE set and no completion args, the binary prints its registration script.
    command("bazarr")
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}

#[test]
fn completions_generates_nushell_script() {
    command("bazarr")
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern bazarr"));
}

#[test]
fn man_generates_pages() {
    let dir = std::env::temp_dir().join(format!("bazarr-man-test-{}", std::process::id()));
    command("bazarr")
        .args(["man", dir.to_str().unwrap()])
        .assert()
        .success();
    assert!(dir.join("bazarr.1").exists());
}

#[test]
fn verbosity_flag_parses() {
    // `-v` parses on the top-level command; completions short-circuit before any client.
    command("bazarr")
        .args(["-v", "completions", "bash"])
        .assert()
        .success();
}

/// Asserts clap rejects arguments before any request reaches the mock.
async fn assert_rejected_before_request(args: &[&str], flag: &str) {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", args).await;
    run.assert_code(2);
    assert!(contains(flag).eval(&run.stderr), "{}", run.stderr);
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn list_rejects_monitored_with_unmonitored() {
    assert_rejected_before_request(
        &["series", "list", "--monitored", "--unmonitored"],
        "--unmonitored",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_zero_id_is_a_usage_error_naming_the_flag() {
    assert_rejected_before_request(
        &["episodes", "list", "--series-id", "0"],
        "--series-id <SERIES_ID>",
    )
    .await;
    assert_rejected_before_request(
        &["movies", "list", "--movie-id=-1"],
        "--movie-id <MOVIE_ID>",
    )
    .await;
    assert_rejected_before_request(&["system", "jobs", "delete", "0"], "<ID>").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn list_rejects_a_non_numeric_profile() {
    assert_rejected_before_request(&["movies", "list", "--profile", "abc"], "`none`").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_list_rejects_a_series_only_sort_column() {
    assert_rejected_before_request(
        &["movies", "list", "--sort", "episode-file-count"],
        "episode-file-count",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_rejects_gss_with_no_gss() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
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
                "--gss",
                "--no-gss",
            ],
        )
        .await;
    run.assert_code(2);
    assert!(
        contains("cannot be used with").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_sync_rejects_no_fix_framerate_with_fix_framerate() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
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
                "--no-fix-framerate",
                "--fix-framerate",
            ],
        )
        .await;
    run.assert_code(2);
    assert!(
        contains("cannot be used with").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_requires_path_or_subtitles_id() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "subtitles",
                "translate",
                "--type",
                "episode",
                "--id",
                "10",
                "--language",
                "es",
            ],
        )
        .await;
    run.assert_code(2);
    assert!(
        contains("the following required arguments were not provided",).eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitles_translate_rejects_path_with_subtitles_id() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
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
                "--subtitles-id",
                "42",
            ],
        )
        .await;
    run.assert_code(2);
    assert!(
        contains("cannot be used with").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_list_requires_an_id_filter() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", &["episodes", "list"]).await;
    run.assert_code(2);
    assert!(contains("required").eval(&run.stderr), "{}", run.stderr);
    bazarr.assert_no_request();
}

#[test]
fn missing_api_key_errors_clearly() {
    let env = bazarr_core::env::MapEnv::new().with("BAZARR_CONFIG", empty_config());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = bazarr_cli::run_with_env(
        ["bazarr", "status"],
        &env,
        bazarr_cli::Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    assert_eq!(
        format!("{code:?}"),
        format!("{:?}", std::process::ExitCode::FAILURE)
    );
    assert!(contains("no API key configured").eval(&String::from_utf8(err).unwrap()));
}

#[tokio::test(flavor = "multi_thread")]
async fn set_profile_requires_profile_id() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", &["series", "set-profile", "1"]).await;
    run.assert_code(2);
    assert!(contains("--profile-id").eval(&run.stderr), "{}", run.stderr);
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn set_profile_rejects_clear_flag() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run("table", &["movies", "set-profile", "1", "--clear"])
        .await;
    run.assert_code(2);
    assert!(
        contains("unexpected argument '--clear'").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn clear_profile_requires_an_id() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr.run("table", &["series", "clear-profile"]).await;
    run.assert_code(2);
    assert!(
        contains("<SERIES_ID>...").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn series_clear_profile_sends_null_profile() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/series", Canned::no_content());
    let run = bazarr
        .run("table", &["series", "clear-profile", "--yes", "1"])
        .await;
    assert!(
        contains("Done clear_profile for series 1").eval(run.success()),
        "{}",
        run.stdout
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .set_profile(&const { [SeriesId::new(1).unwrap()] }, None)
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_clear_profile_sends_null_profile() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/movies", Canned::no_content());
    let run = bazarr
        .run("table", &["movies", "clear-profile", "--yes", "1", "2"])
        .await;
    assert!(
        contains("Done clear_profile for movies 1, 2").eval(run.success()),
        "{}",
        run.stdout
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.movies()
                .set_profile(
                    &const { [MovieId::new(1).unwrap(), MovieId::new(2).unwrap()] },
                    None,
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_set_profile_sends_profile_id() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/series", Canned::no_content());
    let run = bazarr
        .run(
            "table",
            &["series", "set-profile", "1", "--profile-id", "5"],
        )
        .await;
    assert!(
        contains("Done set_profile for series 1").eval(run.success()),
        "{}",
        run.stdout
    );
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.series()
                .set_profile(
                    &const { [SeriesId::new(1).unwrap()] },
                    Some(ProfileId::new(5).unwrap()),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn system_jobs_delete_prints_deleted_job() {
    let bazarr =
        MemoryBazarr::with_response(Method::DELETE, "/api/system/jobs", Canned::no_content());
    let run = bazarr
        .run("table", &["system", "jobs", "delete", "--yes", "5"])
        .await;
    assert_eq!(run.success(), "Done delete_system_job for job 5\n");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| { c.jobs().delete(JobId::new(5).unwrap()).await }).await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_delete_prints_deleted_entry() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/episodes/blacklist",
        Canned::no_content(),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "blacklist",
                "delete",
                "--yes",
                "--provider",
                "p",
                "--subs-id",
                "s",
            ],
        )
        .await;
    assert_eq!(run.success(), "Done delete_blacklist for subtitle s\n");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.blacklist()
                .delete(
                    MediaKind::Episode,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "p".to_owned(),
                        subs_id: "s".to_owned(),
                    }),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_blacklist_delete_prints_deleted_entry() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/movies/blacklist",
        Canned::no_content(),
    );
    let run = bazarr
        .run(
            "table",
            &[
                "movies",
                "blacklist",
                "delete",
                "--yes",
                "--provider",
                "p",
                "--subs-id",
                "s",
            ],
        )
        .await;
    assert_eq!(run.success(), "Done delete_blacklist for subtitle s\n");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.blacklist()
                .delete(
                    MediaKind::Movie,
                    &BlacklistSelector::Entry(ProviderSubtitle {
                        provider: "p".to_owned(),
                        subs_id: "s".to_owned(),
                    }),
                )
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_blacklist_delete_all_prints_cleared_blacklist() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/episodes/blacklist",
        Canned::no_content(),
    );
    let run = bazarr
        .run(
            "table",
            &["episodes", "blacklist", "delete", "--yes", "--all"],
        )
        .await;
    assert_eq!(run.success(), "Done delete_blacklist\n");
    assert_eq!(
        bazarr.single_request(),
        request_of(async |c| {
            c.blacklist()
                .delete(MediaKind::Episode, &BlacklistSelector::All)
                .await
        })
        .await
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn history_stats_rejects_bad_time_frame() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run("table", &["history", "stats", "--time-frame", "decade"])
        .await;
    run.assert_code(2);
    assert!(contains("time-frame").eval(&run.stderr), "{}", run.stderr);
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn blacklist_delete_rejects_all_with_provider() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run(
            "table",
            &[
                "episodes",
                "blacklist",
                "delete",
                "--all",
                "--provider",
                "opensubtitles",
            ],
        )
        .await;
    run.assert_code(2);
    assert!(contains("--provider").eval(&run.stderr), "{}", run.stderr);
    bazarr.assert_no_request();
}

#[tokio::test(flavor = "multi_thread")]
async fn blacklist_delete_requires_a_selector() {
    let bazarr = MemoryBazarr::new();
    let run = bazarr
        .run("table", &["episodes", "blacklist", "delete"])
        .await;
    run.assert_code(2);
    assert!(
        contains("specify either all, or both").eval(&run.stderr),
        "{}",
        run.stderr
    );
    bazarr.assert_no_request();
}

/// Parameters are built before configuration loads, so arguments they reject
/// are a usage error even when the configuration cannot be read.
#[tokio::test(flavor = "multi_thread")]
async fn rejected_parameters_are_a_usage_error_before_config_loads() {
    // A directory, which no configuration load can read.
    let unreadable = std::env::temp_dir();
    let bazarr = MemoryBazarr::new();
    let args = [
        "subtitles",
        "tracks",
        "list",
        "--subtitles-path",
        "/tv/ep.en.srt",
        "--episode-id",
        "10",
    ];
    let valid = bazarr
        .run_with_config(unreadable.clone(), "table", &args)
        .await;
    let expected = format!(
        "bazarr: configuration error: could not read the config file {}: ",
        unreadable.display()
    );
    assert!(valid.failure().starts_with(&expected), "{}", valid.stderr);

    let mut both_ids = args.to_vec();
    both_ids.extend(["--movie-id", "3"]);
    let run = bazarr.run_with_config(unreadable, "table", &both_ids).await;
    let stderr = run.usage_error();
    assert!(
        stderr.starts_with(
            "error: give at most one of --episode-id and --movie-id\n\n\
             Usage: bazarr subtitles tracks list "
        ),
        "{stderr}"
    );
    assert!(!stderr.contains("config"), "{stderr}");
    bazarr.assert_no_request();
}

#[cfg(unix)]
#[test]
fn the_default_config_file_may_be_missing_but_not_unreadable() {
    let home = std::env::temp_dir().join(format!("bazarr-cli-home-{}", std::process::id()));
    // An empty variable counts as unset, which leaves the default path.
    let env = [("BAZARR_CONFIG", ""), ("HOME", home.to_str().unwrap())];
    let missing = spawn("table", &["status"], &env);

    let config = home.join(".config/bazarr/config.toml");
    std::fs::create_dir_all(&config).unwrap();
    let unreadable = spawn("table", &["status"], &env);
    std::fs::remove_dir_all(&home).unwrap();

    assert!(
        attempted_request().eval(missing.failure()),
        "{}",
        missing.stderr
    );
    assert!(
        contains(format!("config file {}", config.display())).eval(unreadable.failure()),
        "{}",
        unreadable.stderr
    );
}

/// Matches stderr carrying core's debug-level line for a failed request.
fn core_debug_line() -> impl Predicate<str> {
    contains("DEBUG")
        .and(contains("bazarr_core::client"))
        .and(contains("API request failed"))
}

/// Matches stderr carrying a tracing line below error level.
fn below_error_log_line() -> impl Predicate<str> {
    contains("TRACE")
        .or(contains("DEBUG"))
        .or(contains("INFO"))
        .or(contains("WARN"))
}

/// Matches stderr carrying a tracing line at any level.
fn any_log_line() -> impl Predicate<str> {
    below_error_log_line().or(contains("ERROR"))
}

/// Matches the CLI's error for the refused connection, proving the request
/// was attempted so an absent log line is meaningful.
fn attempted_request() -> impl Predicate<str> {
    contains("connection refused")
}

#[test]
fn log_level_env_enables_core_debug() {
    let run = spawn("table", &["status"], &[("BAZARR_LOG_LEVEL", "debug")]);
    assert!(core_debug_line().eval(run.failure()), "{}", run.stderr);
}

#[test]
fn log_level_config_enables_core_debug() {
    let config = std::env::temp_dir().join(format!(
        "bazarr-cli-log-level-test-{}.toml",
        std::process::id()
    ));
    std::fs::write(&config, "[log]\nlevel = \"debug\"\n").unwrap();

    let run = spawn(
        "table",
        &["status"],
        &[("BAZARR_CONFIG", config.to_str().unwrap())],
    );
    std::fs::remove_file(&config).unwrap();
    assert!(core_debug_line().eval(run.failure()), "{}", run.stderr);
}

#[test]
fn the_config_file_may_hold_the_mcp_table_but_no_unknown_one() {
    let config = std::env::temp_dir().join(format!(
        "bazarr-cli-tables-test-{}.toml",
        std::process::id()
    ));
    let run_with = |text: &str| {
        std::fs::write(&config, text).unwrap();
        let env = [("BAZARR_CONFIG", config.to_str().unwrap())];
        spawn("table", &["status"], &env)
    };
    let shared = run_with("[mcp]\nread_only = true\n");
    let misspelled = run_with("[mpc]\nread_only = true\n");
    std::fs::remove_file(&config).unwrap();

    assert!(
        attempted_request().eval(shared.failure()),
        "{}",
        shared.stderr
    );
    assert!(
        contains(" at line 1, column 2: unknown key, expected one of `base_url`")
            .and(contains("`mcp`"))
            .eval(misspelled.failure()),
        "{}",
        misspelled.stderr
    );
}

#[test]
fn quiet_flag_overrides_log_level_env() {
    let run = spawn("table", &["status", "-q"], &[("BAZARR_LOG_LEVEL", "debug")]);
    assert!(
        attempted_request()
            .and(any_log_line().not())
            .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn rust_log_overrides_flags_and_log_level_env() {
    let run = spawn(
        "table",
        &["status", "-vvv"],
        &[("RUST_LOG", "off"), ("BAZARR_LOG_LEVEL", "debug")],
    );
    assert!(
        attempted_request()
            .and(any_log_line().not())
            .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn an_invalid_rust_log_warns_and_leaves_the_flags_in_charge() {
    let run = spawn(
        "table",
        &["status", "-vvv"],
        &[("RUST_LOG", "bazarr_core=debug=x")],
    );
    assert!(
        starts_with(
            "bazarr: warning: ignoring invalid RUST_LOG \"bazarr_core=debug=x\" \
             (expected directives such as debug or bazarr_core=debug); using debug\n"
        )
        .and(core_debug_line())
        .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn an_empty_rust_log_counts_as_unset() {
    let run = spawn("table", &["status", "-vvv"], &[("RUST_LOG", "")]);
    assert!(
        core_debug_line()
            .and(contains("warning").not())
            .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn unconfigured_log_level_reports_errors_only() {
    let run = spawn("table", &["status"], &[]);
    assert!(
        attempted_request()
            .and(below_error_log_line().not())
            .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn invalid_log_level_warns_and_reports_errors_only() {
    let run = spawn("table", &["status"], &[("BAZARR_LOG_LEVEL", "loud")]);
    assert!(
        contains(
            "bazarr: warning: ignoring invalid log level \"loud\" \
                 (expected trace, debug, info, warn, error or off); using error\n",
        )
        .and(attempted_request())
        .and(below_error_log_line().not())
        .eval(run.failure()),
        "{}",
        run.stderr
    );
}

#[test]
fn verbose_logs_that_closed_stderr_refuses_do_not_stop_the_command() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = std_command("bazarr")
        .args(["--base-url", UNREACHABLE, "--api-key", "test-key"])
        .args(["-vvvv", "status"])
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

/// Runs `bazarr -vvvv status` against a closed port with stderr captured,
/// `NO_COLOR` set to `no_color` and `RUST_LOG` unset, returning stderr.
fn trace_a_failed_request(no_color: Option<&str>) -> String {
    let mut cmd = command("bazarr");
    cmd.env_remove("NO_COLOR");
    if let Some(value) = no_color {
        cmd.env("NO_COLOR", value);
    }
    let output = cmd
        .args(["--base-url", UNREACHABLE, "--api-key", "test-key"])
        .args(["-vvvv", "status"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn verbose_logs_reach_redirected_stderr_without_escape_codes() {
    for no_color in [None, Some("1")] {
        let stderr = trace_a_failed_request(no_color);
        assert!(
            stderr
                .lines()
                .any(|line| line.contains("API request failed") && line.contains("elapsed_ms")),
            "{no_color:?}: {stderr}"
        );
        assert!(!stderr.contains("\x1b["), "{no_color:?}: {stderr:?}");
    }
}
