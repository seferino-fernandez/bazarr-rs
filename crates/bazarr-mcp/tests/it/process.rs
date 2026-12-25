//! The `bazarr-mcp` binary run as a process: its help, completions, man
//! pages and startup failure.

use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::process::Stdio;

use crate::common::{command, process};
use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, starts_with};

#[test]
fn help_lists_verbosity_flags() {
    command("bazarr-mcp")
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--verbose").and(contains("--quiet")));
}

#[test]
fn help_describes_the_confirmation_modes() {
    command("bazarr-mcp")
        .arg("--help")
        .assert()
        .success()
        .stdout(
            contains("BAZARR_MCP_CONFIRM_DESTRUCTIVE")
                .and(contains("confirm_destructive"))
                .and(contains("auto (default)"))
                .and(contains("require"))
                .and(contains("off")),
        );
}

#[test]
fn completions_generates_static_script() {
    command("bazarr-mcp")
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("bazarr-mcp"));
}

#[test]
fn completions_generates_nushell_script() {
    command("bazarr-mcp")
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern bazarr-mcp"));
}

#[test]
fn man_generates_pages() {
    let dir = tempfile::tempdir().unwrap();
    let pages = dir.path().join("man");
    command("bazarr-mcp")
        .arg("man")
        .arg(&pages)
        .assert()
        .success();
    assert!(pages.join("bazarr-mcp.1").exists());
}

#[test]
fn a_man_failure_names_the_directory() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let pages = file.path().join("man");
    let message = format!(
        "bazarr-mcp: could not write man pages to {}: ",
        pages.display()
    );
    command("bazarr-mcp")
        .arg("man")
        .arg(&pages)
        .assert()
        .code(1)
        .stderr(starts_with(message));
}

#[test]
fn dynamic_completion_registration() {
    // With COMPLETE set and no completion args, the binary prints its registration script.
    command("bazarr-mcp")
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}

/// What the server logs to a piped stderr with `RUST_LOG` set to `filter`,
/// from its start until its standard input closes.
fn logged_with(filter: &str) -> String {
    let output = command("bazarr-mcp")
        .env_remove("NO_COLOR")
        .env("BAZARR_API_KEY", "test-key")
        .env("RUST_LOG", filter)
        .write_stdin("")
        .output()
        .unwrap();
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn an_invalid_rust_log_is_ignored_with_one_warning_line() {
    for value in ["bazarr_mcp=loud", "loud"] {
        let stderr = logged_with(value);
        assert_eq!(
            stderr.lines().next(),
            Some(
                format!(
                    "bazarr-mcp: warning: ignoring invalid RUST_LOG \"{value}\" \
                     (expected directives such as debug or bazarr_core=debug); using info"
                )
                .as_str()
            ),
            "stderr: {stderr}"
        );
        assert_eq!(stderr.matches("RUST_LOG").count(), 1, "stderr: {stderr}");
        assert!(stderr.contains("bazarr-mcp starting"), "stderr: {stderr}");
    }
}

#[test]
fn an_empty_rust_log_counts_as_unset() {
    let stderr = logged_with("");
    assert!(!stderr.contains("RUST_LOG"), "stderr: {stderr}");
    assert!(stderr.contains("bazarr-mcp starting"), "stderr: {stderr}");
}

#[test]
fn a_piped_log_has_no_colour_codes() {
    let stderr = logged_with("info");
    assert!(stderr.contains("bazarr-mcp starting"), "stderr: {stderr}");
    assert!(!stderr.contains('\u{1b}'), "stderr: {stderr:?}");
}

#[test]
fn a_config_failure_is_one_public_line_and_exit_status_1() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "[mcp]\nconfirm_destructive = \"maybe\"\n").unwrap();
    let output = command("bazarr-mcp")
        .arg("--config")
        .arg(&config)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 1, "stderr: {stderr}");
    assert!(lines[0].starts_with("bazarr-mcp: "), "stderr: {stderr}");
    for leaked in ["Error:", "Caused by", "backtrace", "Config(", "Toml {"] {
        assert!(!stderr.contains(leaked), "stderr: {stderr}");
    }
    assert_eq!(output.stdout, b"");
}

/// A stderr that refuses every write.
fn refusing_stderr() -> PipeWriter {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer
}

#[test]
fn a_config_failure_exits_with_status_1_when_stderr_cannot_be_written() {
    let dir = tempfile::tempdir().unwrap();
    let status = process("bazarr-mcp")
        .arg("--config")
        .arg(dir.path().join("missing.toml"))
        .stderr(refusing_stderr())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn the_server_answers_when_stderr_cannot_be_written() {
    let mut server = process("bazarr-mcp")
        .env("BAZARR_API_KEY", "test-key")
        .env("RUST_LOG", "bazarr_mcp=loud")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(refusing_stderr())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18","capabilities":{{}},"clientInfo":{{"name":"test","version":"1"}}}}}}"#
    )
    .unwrap();
    let mut reply = String::new();
    BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut reply)
        .unwrap();
    drop(stdin);
    server.wait().unwrap();
    assert!(reply.contains("\"serverInfo\""), "reply: {reply:?}");
}
