//! Shared harness for the CLI's integration tests.
//!
//! [`MemoryBazarr`] runs the CLI in-process through an injected core client
//! and records typed calls. [`command`] is the one way a test spawns a
//! binary, and [`spawn`] runs `bazarr` against an address nothing listens
//! on. [`Run`] holds the exit status, stdout and stderr of one invocation.
//!
//! Every test module in `tests/it` reaches it as `crate::common`.

use std::path::{Path, PathBuf};
use std::process::{ExitCode, Output};

use bazarr_core::Method;
use bazarr_core::env::MapEnv;
use bazarr_core::models::Paging;
use bazarr_core::testing::{Canned, InMemory, Recorded, RecordedBody};

use assert_cmd::Command;
use serde_json::Value;

/// Synthetic API key supplied to spawned CLI processes.
pub(crate) const API_KEY: &str = "test-key";

/// The request a paged list sends without `--page` or `--page-size`.
pub(crate) const FIRST_PAGE: Paging = Paging::window(0, 50);

/// A base URL nothing listens on, so a spawned command that reaches the
/// network fails at once with a refused connection.
pub(crate) const UNREACHABLE: &str = "http://127.0.0.1:1";

/// Starts building a run of the binary `bin` in a hermetic environment.
///
/// The environment is cleared, so nothing from the host, such as a
/// developer's `BAZARR_*` settings, a proxy or `CLICOLOR_FORCE`, reaches the
/// child. It then holds only `NO_COLOR=1`, `TZ=UTC` and a `BAZARR_CONFIG`
/// naming an empty file, plus two variables when they are set:
/// `LLVM_PROFILE_FILE`, so a coverage run still counts what the child executes,
/// and `SystemRoot`, without which Windows cannot open a socket.
pub(crate) fn command(bin: &str) -> Command {
    Command::from_std(std_command(bin))
}

/// Starts the run [`command`] starts, as the standard library's builder, for
/// a test that chooses the child's streams.
pub(crate) fn std_command(bin: &str) -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin(bin));
    command
        .env_clear()
        .env("NO_COLOR", "1")
        .env("TZ", "UTC")
        .env("BAZARR_CONFIG", empty_config());
    for name in ["LLVM_PROFILE_FILE", "SystemRoot"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// Runs `bazarr --output <format> <args>` against [`UNREACHABLE`] with the
/// test API key, after setting each `(name, value)` in `env`.
pub(crate) fn spawn(format: &str, args: &[&str], env: &[(&str, &str)]) -> Run {
    let output = command("bazarr")
        .args(["--base-url", UNREACHABLE, "--api-key", API_KEY])
        .args(["--output", format])
        .args(args)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    Run::new(args, output)
}

/// An in-memory Bazarr for typed core-call and rendering assertions.
#[derive(Default)]
pub(crate) struct MemoryBazarr {
    adapter: InMemory,
}

impl MemoryBazarr {
    /// Creates an adapter without responses or requests.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Creates an adapter answering `method` on `route`.
    pub(crate) fn with_response(method: Method, route: &'static str, response: Canned) -> Self {
        let bazarr = Self::new();
        bazarr.respond(method, route, response);
        bazarr
    }

    /// Creates an adapter answering the method and route of `request`.
    pub(crate) fn answering(request: &Recorded, response: Canned) -> Self {
        // Each test registers a handful of routes, so leaking them is cheaper
        // than threading a lifetime through the adapter.
        let route: &'static str = Box::leak(request.route.clone().into_boxed_str());
        Self::with_response(request.method.clone(), route, response)
    }

    /// Registers a canned response for `method` on `route`.
    pub(crate) fn respond(&self, method: Method, route: &'static str, response: Canned) {
        self.adapter.respond(method, route, response);
    }

    /// Returns a client sharing this adapter's responses and requests.
    pub(crate) fn client(&self) -> bazarr_core::BazarrClient {
        self.adapter.client()
    }

    /// Runs the CLI outside the test runtime with isolated configuration.
    pub(crate) async fn run(&self, format: &str, args: &[&str]) -> Run {
        self.run_with_config(empty_config(), format, args).await
    }

    /// Runs the CLI as [`run`](Self::run) does, with `BAZARR_CONFIG` set to
    /// `config`.
    pub(crate) async fn run_with_config(
        &self,
        config: PathBuf,
        format: &str,
        args: &[&str],
    ) -> Run {
        let mut argv = vec![
            "bazarr".to_owned(),
            "--output".to_owned(),
            format.to_owned(),
        ];
        argv.extend(args.iter().map(ToString::to_string));
        let client = self.client();
        let result = tokio::task::spawn_blocking(move || {
            let env = MapEnv::new().with("BAZARR_CONFIG", config);
            let mut out = Vec::new();
            let mut err = Vec::new();
            let code = bazarr_cli::run_with_client(
                argv,
                &env,
                client,
                bazarr_cli::Stdio {
                    out: &mut out,
                    err: &mut err,
                    stdin: &mut &b""[..],
                },
            );
            (code, out, err)
        })
        .await
        .unwrap();
        Run::in_process(args, result)
    }

    /// Returns requests in arrival order.
    pub(crate) fn requests(&self) -> Vec<Recorded> {
        self.adapter.requests()
    }

    /// Returns the sole request, failing if there were zero or several.
    pub(crate) fn single_request(&self) -> Recorded {
        let mut requests = self.requests();
        assert_eq!(requests.len(), 1, "expected one request, got {requests:?}");
        requests.pop().unwrap()
    }

    /// Asserts that the CLI made no core request.
    pub(crate) fn assert_no_request(&self) {
        assert!(
            self.requests().is_empty(),
            "expected no request, got {:?}",
            self.requests()
        );
    }
}

/// Returns the path of an empty configuration file, which keeps a
/// developer's own one out of a run.
pub(crate) fn empty_config() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/empty.toml")
}

/// The exit status and output of one `bazarr` invocation.
pub(crate) struct Run {
    args: Vec<String>,
    code: Option<i32>,
    /// Everything the command wrote to stdout.
    pub stdout: String,
    /// Everything the command wrote to stderr.
    pub stderr: String,
}

impl Run {
    fn new(args: &[&str], output: Output) -> Self {
        Self {
            args: args.iter().map(ToString::to_string).collect(),
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn in_process(args: &[&str], (code, stdout, stderr): (ExitCode, Vec<u8>, Vec<u8>)) -> Self {
        let numeric = (0..=4_u8)
            .find(|n| format!("{code:?}") == format!("{:?}", ExitCode::from(*n)))
            .unwrap();
        Self {
            args: args.iter().map(ToString::to_string).collect(),
            code: Some(i32::from(numeric)),
            stdout: String::from_utf8(stdout).unwrap(),
            stderr: String::from_utf8(stderr).unwrap(),
        }
    }

    /// The exit code, or `None` when a signal ended the process.
    pub(crate) fn code(&self) -> Option<i32> {
        self.code
    }

    /// Asserts a specific exit code, including clap's usage-error code 2.
    pub(crate) fn assert_code(&self, expected: i32) {
        assert_eq!(
            self.code,
            Some(expected),
            "bazarr {:?}: {}",
            self.args,
            self.stderr
        );
    }

    /// Asserts the command exited `0`, and returns its stdout.
    pub(crate) fn success(&self) -> &str {
        assert_eq!(
            self.code,
            Some(0),
            "bazarr {:?} failed: {}",
            self.args,
            self.stderr
        );
        &self.stdout
    }

    /// Asserts the command exited `1` with nothing on stdout, and returns its
    /// stderr.
    pub(crate) fn failure(&self) -> &str {
        assert_eq!(
            self.code,
            Some(1),
            "bazarr {:?} should fail; stdout: {}",
            self.args,
            self.stdout
        );
        assert_eq!(self.stdout, "", "bazarr {:?} stdout", self.args);
        &self.stderr
    }

    /// Asserts the command exited `2` with nothing on stdout, and returns its
    /// stderr: clap's usage error.
    pub(crate) fn usage_error(&self) -> &str {
        assert_eq!(
            self.code,
            Some(2),
            "bazarr {:?} should be a usage error; stdout: {}",
            self.args,
            self.stdout
        );
        assert_eq!(self.stdout, "", "bazarr {:?} stdout", self.args);
        &self.stderr
    }

    /// Asserts the command exited `3`, a check that ran and reported
    /// failure, and returns its stderr. The check's result is still printed;
    /// read it from the public `stdout` field.
    pub(crate) fn check_failed(&self) -> &str {
        assert_eq!(
            self.code,
            Some(3),
            "bazarr {:?} should report a failed check; stdout: {}",
            self.args,
            self.stdout
        );
        &self.stderr
    }

    /// Asserts the command exited `4` with the jobs-list note as its only
    /// stderr, and returns its stdout: Bazarr queued the write.
    pub(crate) fn queued(&self) -> &str {
        assert_eq!(
            self.code,
            Some(4),
            "bazarr {:?} should be queued: {}",
            self.args,
            self.stderr
        );
        assert_eq!(
            self.stderr, "bazarr: note: accepted, not done yet; see `bazarr system jobs list`\n",
            "bazarr {:?} stderr",
            self.args
        );
        &self.stdout
    }

    /// Asserts the command printed exactly `line` on stdout, and exited `4`
    /// when `line` is a queued receipt's card or `0` otherwise.
    pub(crate) fn assert_line(&self, line: &str) {
        let stdout = if line.starts_with("Queued ") {
            self.queued()
        } else {
            self.success()
        };
        assert_eq!(stdout, format!("{line}\n"), "bazarr {:?}", self.args);
    }

    /// Asserts the command printed exactly the receipt `expected` on stdout,
    /// and exited `4` when it is queued or `0` otherwise.
    pub(crate) fn assert_receipt(&self, expected: &Value) {
        let stdout = if expected["queued"] == Value::Bool(true) {
            self.queued()
        } else {
            self.success()
        };
        let parsed: Value = serde_json::from_str(stdout).unwrap();
        assert_eq!(&parsed, expected);
    }

    /// Asserts the command succeeded and parses its stdout as JSON.
    pub(crate) fn json(&self) -> Value {
        serde_json::from_str(self.success()).unwrap()
    }

    /// Asserts the command succeeded and returns the cells of every table
    /// line on stdout, header row first. Border and separator lines and any
    /// text outside the table are skipped.
    pub(crate) fn table(&self) -> Vec<Vec<String>> {
        self.success()
            .lines()
            .filter_map(|line| line.strip_prefix('|'))
            .filter(|line| !line.chars().all(|c| matches!(c, '-' | '=' | '+' | '|')))
            .map(|line| {
                line.strip_suffix('|')
                    .unwrap()
                    .split('|')
                    .map(|cell| cell.trim().to_string())
                    .collect()
            })
            .collect()
    }

    /// Asserts the command succeeded and returns the lines on stdout that
    /// are not part of a table, such as a paging footer or section title.
    pub(crate) fn text_lines(&self) -> Vec<&str> {
        self.success()
            .lines()
            .filter(|line| !line.starts_with('|') && !line.starts_with('+'))
            .collect()
    }
}

/// Runs a write in table and JSON modes, checking its typed core call, its
/// table `line` and its JSON `receipt`. Returns the JSON run's request for
/// additional body assertions.
pub(crate) async fn assert_write(
    expected: Recorded,
    args: &[&str],
    receipt: &Value,
    line: &str,
) -> Recorded {
    let mut request = expected.clone();
    for format in ["table", "json"] {
        let bazarr = MemoryBazarr::answering(&expected, Canned::no_content());
        let run = bazarr.run(format, args).await;
        if format == "table" {
            run.assert_line(line);
        } else {
            run.assert_receipt(receipt);
        }
        request = bazarr.single_request();
        assert_eq!(request, expected);
    }
    request
}

/// Asserts the recorded multipart body contains the expected file and bytes.
pub(crate) fn assert_multipart_file(request: &Recorded, filename: &str, contents: &str) {
    assert_eq!(
        request.body,
        RecordedBody::Multipart {
            field: "file",
            filename: filename.to_owned(),
            bytes: contents.as_bytes().to_vec(),
        }
    );
}

/// Converts string literals into the owned cells [`Run::table`] returns.
pub(crate) fn cells(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

/// A subtitle file written under the system temp directory for an upload
/// test, removed again when dropped.
pub(crate) struct SubtitleFile {
    path: PathBuf,
}

impl SubtitleFile {
    /// Writes `contents` to a fresh directory unique to this process and
    /// `name`, keeping `name` as the filename so its extension survives.
    pub(crate) fn new(name: &str, contents: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("bazarr-cli-upload-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, contents).unwrap();
        Self { path }
    }

    /// The file's path, as passed to `--file`.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SubtitleFile {
    fn drop(&mut self) {
        if let Some(dir) = self.path.parent() {
            // Best effort: a leftover temp directory does not affect results.
            drop(std::fs::remove_dir_all(dir));
        }
    }
}

/// Parses a recorded fixture body as the CLI's JSON output prints it, with
/// absent fields left out.
pub(crate) fn fixture_json(body: &str) -> Value {
    without_nulls(serde_json::from_str(body).unwrap())
}

/// Drops every `null` member from `value`'s objects, as the CLI's JSON output
/// omits absent fields.
pub(crate) fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(_, member)| !member.is_null())
                .map(|(key, member)| (key, without_nulls(member)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(without_nulls).collect()),
        scalar @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => scalar,
    }
}

/// Replaces the card's `Started` time, which the CLI shows in the host's
/// local time zone, with a marker once it has the `YYYY-MM-DD HH:MM` shape.
pub(crate) fn with_started_masked(card: &str) -> String {
    card.lines()
        .map(|line| match line.strip_prefix("  Started    ") {
            Some(time) => {
                let shape: String = time
                    .chars()
                    .map(|c| if c.is_ascii_digit() { '9' } else { c })
                    .collect();
                assert_eq!(shape, "9999-99-99 99:99", "{line}");
                "  Started    <local time>".to_owned()
            }
            None => line.to_owned(),
        })
        .map(|line| line + "\n")
        .collect()
}
