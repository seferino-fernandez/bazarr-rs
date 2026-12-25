//! The documented exit codes, the one-line error text and the order of
//! stdout and stderr, run in-process.

use std::io::{self, Write};
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use bazarr_cli::{Output, Stdio, run_with_client, run_with_env};
use bazarr_core::Method;
use bazarr_core::env::MapEnv;
use bazarr_core::testing::{Canned, fixtures};
use serde_json::json;

use crate::common::{MemoryBazarr, empty_config};

/// The process status of each documented outcome.
const SUCCESS: u8 = 0;
const RUNTIME: u8 = 1;
const USAGE: u8 = 2;
const CHECK_FAILED: u8 = 3;
const QUEUED: u8 = 4;

/// The arguments of a queued write: syncing an episode's subtitle.
const SYNC: [&str; 11] = [
    "subtitles",
    "sync",
    "--yes",
    "--type",
    "episode",
    "--id",
    "10",
    "--language",
    "en",
    "--path",
    "/tv/ep.en.srt",
];

/// Every write either stream received, in order.
type Log = Arc<Mutex<Vec<(Stream, Vec<u8>)>>>;

/// Which stream a [`Shared`] writer stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Out,
    Err,
}

/// One end of a log both streams append to, so a test sees the order the
/// CLI wrote stdout and stderr in.
struct Shared {
    stream: Stream,
    log: Log,
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.log
            .lock()
            .map_err(|_poisoned| io::Error::other("poisoned test log"))?
            .push((self.stream, bytes.to_vec()));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Output for Shared {}

/// What one in-process run produced: its status, and every write in order.
struct Ran {
    code: ExitCode,
    writes: Vec<(Stream, Vec<u8>)>,
}

impl Ran {
    fn text(&self, stream: Stream) -> String {
        let bytes: Vec<u8> = self
            .writes
            .iter()
            .filter(|(s, _)| *s == stream)
            .flat_map(|(_, bytes)| bytes.clone())
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn stdout(&self) -> String {
        self.text(Stream::Out)
    }

    fn stderr(&self) -> String {
        self.text(Stream::Err)
    }

    /// Streams in the order they were first written after each switch.
    fn order(&self) -> Vec<Stream> {
        let mut order: Vec<Stream> = Vec::new();
        for (stream, bytes) in &self.writes {
            if !bytes.is_empty() && order.last() != Some(stream) {
                order.push(*stream);
            }
        }
        order
    }

    fn assert_code(&self, expected: u8) {
        assert_eq!(
            format!("{:?}", self.code),
            format!("{:?}", ExitCode::from(expected)),
            "stdout: {}\nstderr: {}",
            self.stdout(),
            self.stderr()
        );
    }
}

fn argv(format: &str, args: &[&str]) -> Vec<String> {
    let config = empty_config();
    let config = config.to_str().unwrap();
    let mut argv: Vec<String> = ["bazarr", "--config", config, "-o", format, "-q"]
        .map(ToOwned::to_owned)
        .to_vec();
    argv.extend(args.iter().map(ToString::to_string));
    argv
}

fn shared() -> (Shared, Shared, Log) {
    let log = Arc::new(Mutex::new(Vec::new()));
    (
        Shared {
            stream: Stream::Out,
            log: Arc::clone(&log),
        },
        Shared {
            stream: Stream::Err,
            log: Arc::clone(&log),
        },
        log,
    )
}

fn run(bazarr: &MemoryBazarr, format: &str, args: &[&str]) -> Ran {
    let (mut out, mut err, log) = shared();
    let code = run_with_client(
        argv(format, args),
        &MapEnv::new(),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    let writes = log.lock().unwrap().clone();
    Ran { code, writes }
}

fn queued_sync() -> MemoryBazarr {
    MemoryBazarr::with_response(Method::PATCH, "/api/subtitles", Canned::no_content())
}

#[test]
fn status_exits_zero() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let ran = run(&bazarr, "json", &["status"]);
    ran.assert_code(SUCCESS);
    assert_eq!(ran.stderr(), "");
}

#[test]
fn no_args_prints_help_to_stderr_and_exits_two() {
    let bazarr = MemoryBazarr::new();
    let (mut out, mut err, log) = shared();
    let code = run_with_client(
        ["bazarr"],
        &MapEnv::new(),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    let ran = Ran {
        code,
        writes: log.lock().unwrap().clone(),
    };
    ran.assert_code(USAGE);
    assert_eq!(ran.stdout(), "");
    assert!(
        ran.stderr().contains("Bazarr from the terminal"),
        "{}",
        ran.stderr()
    );
    assert!(ran.stderr().contains("Usage: bazarr"), "{}", ran.stderr());
    bazarr.assert_no_request();
}

#[test]
fn an_unknown_flag_exits_two_without_a_request() {
    let bazarr = MemoryBazarr::new();
    let ran = run(&bazarr, "table", &["status", "--no-such-flag"]);
    ran.assert_code(USAGE);
    assert_eq!(ran.stdout(), "");
    bazarr.assert_no_request();
}

#[test]
fn a_refused_connection_exits_one_with_one_line_naming_no_url() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (mut out, mut err, log) = shared();
    let base_url = format!("http://127.0.0.1:{port}");
    let mut args = argv("table", &["status"]);
    args.extend([
        "--base-url".into(),
        base_url,
        "--api-key".into(),
        "k".into(),
    ]);
    let code = run_with_env(
        args,
        &MapEnv::new(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    let ran = Ran {
        code,
        writes: log.lock().unwrap().clone(),
    };
    ran.assert_code(RUNTIME);
    let stderr = ran.stderr();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.starts_with("bazarr: "), "{stderr}");
    assert!(stderr.contains("refused"), "{stderr}");
    assert!(!stderr.contains("http://"), "{stderr}");
}

#[test]
fn a_failed_webhook_check_exits_three_after_its_result() {
    let bazarr = MemoryBazarr::with_response(
        Method::POST,
        "/api/system/webhooks/test",
        Canned::ok(fixtures::WEBHOOK_TEST_FAILED),
    );
    let ran = run(&bazarr, "table", &["system", "webhooks", "test"]);
    ran.assert_code(CHECK_FAILED);
    assert_eq!(
        ran.stdout(),
        "Webhook test failed: Authentication failed - check username and password\n"
    );
    assert_eq!(ran.stderr(), "bazarr: external webhook test failed\n");
    assert_eq!(ran.order(), [Stream::Out, Stream::Err]);
}

#[test]
fn a_queued_write_exits_four_and_notes_the_jobs_list_after_stdout() {
    let ran = run(&queued_sync(), "table", &SYNC);
    ran.assert_code(QUEUED);
    assert_eq!(ran.stdout(), "Queued sync_subtitles for episode 10\n");
    assert_eq!(
        ran.stderr(),
        "bazarr: note: accepted, not done yet; see `bazarr system jobs list`\n"
    );
    assert_eq!(ran.order(), [Stream::Out, Stream::Err]);
}

#[test]
fn a_write_receipt_as_csv_is_a_header_and_one_row() {
    let ran = run(&queued_sync(), "csv", &SYNC);
    ran.assert_code(QUEUED);
    assert_eq!(
        ran.stdout(),
        "operation,ids,count,queued\nsync_subtitles,10,1,true\n"
    );
}

#[test]
fn a_write_receipt_with_several_ids_joins_them_with_semicolons_in_csv() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/series", Canned::no_content());
    let ran = run(
        &bazarr,
        "csv",
        &["series", "set-profile", "1", "2", "--profile-id", "3"],
    );
    ran.assert_code(SUCCESS);
    assert_eq!(
        ran.stdout(),
        "operation,ids,count,queued\nset_profile,1;2,2,false\n"
    );
    assert_eq!(ran.stderr(), "");
}

#[test]
fn a_completed_write_as_a_table_is_a_done_card() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/series", Canned::no_content());
    let ran = run(
        &bazarr,
        "table",
        &["series", "set-profile", "1", "2", "--profile-id", "3"],
    );
    ran.assert_code(SUCCESS);
    assert_eq!(ran.stdout(), "Done set_profile for series 1, 2\n");
}

#[test]
fn a_write_receipt_as_json_is_exactly_the_receipt_contract() {
    let ran = run(&queued_sync(), "json", &SYNC);
    ran.assert_code(QUEUED);
    assert_eq!(
        ran.stdout(),
        "{\n  \"operation\": \"sync_subtitles\",\n  \"episodeIds\": [\n    10\n  ],\n  \
         \"count\": 1,\n  \"queued\": true\n}\n"
    );
}

#[test]
fn completions_reject_a_machine_output_format_before_writing() {
    for format in ["json", "csv"] {
        let bazarr = MemoryBazarr::new();
        let ran = run(&bazarr, format, &["completions", "zsh"]);
        ran.assert_code(USAGE);
        assert_eq!(ran.stdout(), "", "{format}");
        assert!(
            ran.stderr().starts_with("bazarr: "),
            "{format}: {}",
            ran.stderr()
        );
    }
}

#[test]
fn man_rejects_a_machine_output_format_before_writing() {
    let dir = std::env::temp_dir().join(format!("bazarr-cli-man-{}", std::process::id()));
    let bazarr = MemoryBazarr::new();
    let ran = run(&bazarr, "json", &["man", &dir.to_string_lossy()]);
    ran.assert_code(USAGE);
    assert!(!dir.exists());
}

#[test]
fn man_names_the_directory_it_cannot_write_to() {
    // A regular file cannot hold a directory.
    let dir = empty_config().join("man");
    let dir = dir.to_str().unwrap();
    let ran = run(&MemoryBazarr::new(), "table", &["man", dir]);
    ran.assert_code(RUNTIME);
    let stderr = ran.stderr();
    assert!(
        stderr.starts_with(&format!("bazarr: writing output: {dir}: ")),
        "{stderr}"
    );
}

#[test]
fn a_not_found_error_adds_a_hint_line() {
    let bazarr = MemoryBazarr::with_response(
        Method::POST,
        "/api/series",
        Canned::status(
            404.try_into().unwrap_or_default(),
            json!({"message": "Languages profile not found"}).to_string(),
        ),
    );
    let ran = run(
        &bazarr,
        "table",
        &["series", "set-profile", "1", "--profile-id", "3"],
    );
    ran.assert_code(RUNTIME);
    assert_eq!(
        ran.stderr(),
        "bazarr: Bazarr rejected the request (HTTP 404): Languages profile not found\n\
         bazarr: hint: list the resource to find valid ids\n"
    );
}

#[test]
fn a_gateway_error_on_a_write_warns_before_a_retry_and_on_a_read_does_not() {
    let hint = "bazarr: hint: the request may have reached Bazarr; check before retrying\n";
    for (status, method, route, args, hinted) in [
        (
            502,
            Method::POST,
            "/api/series",
            &["series", "set-profile", "1", "--profile-id", "3"][..],
            true,
        ),
        (
            504,
            Method::PATCH,
            "/api/movies",
            &["movies", "scan-disk", "3"],
            true,
        ),
        (502, Method::GET, "/api/system/status", &["status"], false),
        (504, Method::GET, "/api/system/status", &["status"], false),
    ] {
        let response = Canned::status(status.try_into().unwrap(), "");
        let bazarr = MemoryBazarr::with_response(method, route, response);
        let ran = run(&bazarr, "table", args);
        ran.assert_code(RUNTIME);
        let stderr = ran.stderr();
        assert!(
            stderr.contains(&format!("HTTP {status}")),
            "{args:?}: {stderr}"
        );
        assert_eq!(stderr.ends_with(hint), hinted, "{args:?}: {stderr}");
        assert_eq!(stderr.lines().count(), 1 + usize::from(hinted), "{stderr}");
    }
}

#[test]
fn every_refused_request_prints_the_text_bazarr_sent() {
    let invalid = r#"{"errors": {"id": "not a valid int"}, "message": "Input payload failed"}"#;
    for status in [400, 401, 403, 404, 429, 500] {
        let bazarr = MemoryBazarr::with_response(
            Method::DELETE,
            "/api/system/jobs",
            Canned::status(status.try_into().unwrap(), invalid),
        );
        let ran = run(
            &bazarr,
            "table",
            &["system", "jobs", "delete", "5", "--yes"],
        );
        ran.assert_code(RUNTIME);
        let stderr = ran.stderr();
        let first = stderr.lines().next().unwrap();
        assert!(first.ends_with(&format!(": {invalid}")), "{stderr}");
        let explained = stderr.contains("hint: job 5 is not pending or does not exist\n");
        assert_eq!(explained, status == 400, "{stderr}");
    }
}

#[test]
fn an_authentication_error_hints_at_the_api_key() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::status(401.try_into().unwrap_or_default(), ""),
    );
    let ran = run(&bazarr, "table", &["status"]);
    ran.assert_code(RUNTIME);
    let stderr = ran.stderr();
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines[0], "bazarr: Bazarr rejected the API key (401)");
    assert!(lines[1].starts_with("bazarr: hint: "), "{stderr}");
    assert!(lines[1].contains("--api-key"), "{stderr}");
    assert!(lines[1].contains("BAZARR_API_KEY"), "{stderr}");
}
