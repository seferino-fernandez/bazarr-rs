//! Exercises the public CLI entry point with injected streams and an in-memory core client.

use bazarr_core::Method;
use bazarr_core::env::MapEnv;
use bazarr_core::testing::{Canned, fixtures, request_of};

use std::io::{self, Write};
use std::process::ExitCode;

use crate::common::{MemoryBazarr, empty_config};
use bazarr_cli::{Output, Stdio, run_with_client};
use tokio::runtime::{Builder, Runtime};

fn runtime() -> Runtime {
    Builder::new_multi_thread().enable_all().build().unwrap()
}

fn argv(command: &[&str]) -> Vec<String> {
    let mut args = vec![
        "bazarr".to_string(),
        "--config".to_string(),
        empty_config().to_string_lossy().into_owned(),
        "--base-url".to_string(),
        "ignored-invalid-url".to_string(),
        "--api-key".to_string(),
        "test-key".to_string(),
        "--output".to_string(),
        "json".to_string(),
        "-q".to_string(),
    ];
    args.extend(command.iter().map(|arg| (*arg).to_string()));
    args
}

fn assert_exit(actual: ExitCode, expected: ExitCode) {
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

struct FailingOutput {
    kind: io::ErrorKind,
    on_flush: bool,
}

impl Write for FailingOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.on_flush {
            Ok(bytes.len())
        } else {
            Err(io::Error::new(self.kind, "injected output failure"))
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::new(self.kind, "injected output failure"))
    }
}

impl Output for FailingOutput {}

#[test]
fn read_command_returns_exact_json_and_can_run_twice() {
    let rt = runtime();
    for _ in 0..2 {
        let bazarr = MemoryBazarr::with_response(
            Method::GET,
            "/api/system/ping",
            Canned::ok(fixtures::SYSTEM_PING),
        );
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_with_client(
            argv(&["system", "ping"]),
            &MapEnv::new(),
            bazarr.client(),
            Stdio {
                out: &mut out,
                err: &mut err,
                stdin: &mut &b""[..],
            },
        );
        assert_exit(code, ExitCode::SUCCESS);
        assert_eq!(out, b"{\n  \"status\": \"OK\"\n}\n");
        assert!(err.is_empty(), "{err:?}");
        assert_eq!(
            bazarr.single_request(),
            rt.block_on(request_of(async |c| { c.system().ping().await }))
        );
    }
}

#[test]
fn output_write_and_flush_errors_fail_with_one_error_line() {
    let rt = runtime();
    for on_flush in [false, true] {
        let bazarr = MemoryBazarr::with_response(
            Method::GET,
            "/api/system/ping",
            Canned::ok(fixtures::SYSTEM_PING),
        );
        let mut out = FailingOutput {
            kind: io::ErrorKind::Other,
            on_flush,
        };
        let mut err = Vec::new();
        let code = run_with_client(
            argv(&["system", "ping"]),
            &MapEnv::new(),
            bazarr.client(),
            Stdio {
                out: &mut out,
                err: &mut err,
                stdin: &mut &b""[..],
            },
        );
        assert_exit(code, ExitCode::FAILURE);
        assert_eq!(
            String::from_utf8_lossy(&err),
            "bazarr: writing output: injected output failure\n",
            "on_flush: {on_flush}"
        );
        assert_eq!(
            bazarr.single_request(),
            rt.block_on(request_of(async |c| { c.system().ping().await })),
            "on_flush: {on_flush}"
        );
    }
}

#[test]
fn broken_pipe_on_write_or_flush_succeeds_silently() {
    let rt = runtime();
    for on_flush in [false, true] {
        let bazarr = MemoryBazarr::with_response(
            Method::GET,
            "/api/system/ping",
            Canned::ok(fixtures::SYSTEM_PING),
        );
        let mut out = FailingOutput {
            kind: io::ErrorKind::BrokenPipe,
            on_flush,
        };
        let mut err = Vec::new();
        let code = run_with_client(
            argv(&["system", "ping"]),
            &MapEnv::new(),
            bazarr.client(),
            Stdio {
                out: &mut out,
                err: &mut err,
                stdin: &mut &b""[..],
            },
        );
        assert_exit(code, ExitCode::SUCCESS);
        assert!(err.is_empty(), "on_flush: {on_flush}: {err:?}");
        assert_eq!(
            bazarr.single_request(),
            rt.block_on(request_of(async |c| { c.system().ping().await })),
            "on_flush: {on_flush}"
        );
    }
}

/// Standard error whose reader has gone away.
const CLOSED: FailingOutput = FailingOutput {
    kind: io::ErrorKind::BrokenPipe,
    on_flush: false,
};

#[test]
fn a_warning_that_closed_stderr_refuses_does_not_stop_the_write() {
    let bazarr = MemoryBazarr::with_response(Method::POST, "/api/series", Canned::no_content());
    let env = MapEnv::new()
        .with("BAZARR_CONFIG", empty_config())
        .with("BAZARR_LOG_LEVEL", "loud");
    let mut out = Vec::new();
    let mut err = CLOSED;
    let code = run_with_client(
        ["bazarr", "series", "clear-profile", "1", "--yes"],
        &env,
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    assert_exit(code, ExitCode::SUCCESS);
    assert_eq!(out, b"Done clear_profile for series 1\n");
    assert_eq!(bazarr.single_request().method, Method::POST);
}

#[test]
fn a_usage_error_exits_two_when_stderr_is_closed() {
    let bazarr = MemoryBazarr::new();
    let mut out = Vec::new();
    let mut err = CLOSED;
    let code = run_with_client(
        argv(&["series", "no-such-command"]),
        &MapEnv::new(),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    assert_exit(code, ExitCode::from(2));
    assert_eq!(out, [] as [u8; 0]);
}

#[test]
fn destructive_command_refuses_nonterminal_input_without_a_request() {
    let bazarr = MemoryBazarr::new();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut stdin = &b"yes\n"[..];
    let code = run_with_client(
        argv(&["system", "logs", "clear"]),
        &MapEnv::new(),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut stdin,
        },
    );
    assert_exit(code, ExitCode::from(2));
    assert_eq!(out, [] as [u8; 0]);
    assert_eq!(
        err,
        b"bazarr: clear the Bazarr log is destructive; pass --yes to run it non-interactively\n"
    );
    assert_eq!(stdin, b"yes\n");
    bazarr.assert_no_request();
}

#[test]
fn destructive_command_declined_interactively_exits_one_without_a_request() {
    struct TerminalInput<'a>(&'a [u8]);

    impl io::Read for TerminalInput<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }

    impl io::BufRead for TerminalInput<'_> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.0.fill_buf()
        }

        fn consume(&mut self, amount: usize) {
            self.0.consume(amount);
        }
    }

    impl bazarr_cli::Input for TerminalInput<'_> {
        fn is_terminal(&self) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct TerminalOutput(Vec<u8>);

    impl Write for TerminalOutput {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Output for TerminalOutput {
        fn is_terminal(&self) -> bool {
            true
        }
    }

    let bazarr = MemoryBazarr::new();
    let mut out = Vec::new();
    let mut err = TerminalOutput::default();
    let mut stdin = TerminalInput(b"n\n");
    let code = run_with_client(
        argv(&["system", "logs", "clear"]),
        &MapEnv::new(),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut stdin,
        },
    );
    assert_exit(code, ExitCode::FAILURE);
    assert_eq!(out, [] as [u8; 0]);
    assert_eq!(
        err.0,
        b"bazarr: about to clear the Bazarr log. Proceed? [y/N] bazarr: aborted; nothing was sent\n"
    );
    bazarr.assert_no_request();
}

#[test]
fn short_output_flag_selects_json() {
    let bazarr = MemoryBazarr::with_response(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = run_with_client(
        ["bazarr", "-q", "-o", "json", "status"],
        &MapEnv::new().with("BAZARR_CONFIG", empty_config()),
        bazarr.client(),
        Stdio {
            out: &mut out,
            err: &mut err,
            stdin: &mut &b""[..],
        },
    );
    assert_exit(code, ExitCode::SUCCESS);
    assert!(err.is_empty(), "{err:?}");
    let printed: serde_json::Value = serde_json::from_slice(&out).expect("JSON on stdout");
    assert_eq!(printed["bazarr_version"], "v1.6.0");
}
