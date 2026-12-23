//! The `bazarr-mcp` binary run as a process: its help, completions, man
//! pages and startup failure.

use crate::common::command;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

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
    let dir = std::env::temp_dir().join(format!("bazarr-mcp-man-test-{}", std::process::id()));
    command("bazarr-mcp")
        .args(["man", dir.to_str().unwrap()])
        .assert()
        .success();
    assert!(dir.join("bazarr-mcp.1").exists());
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
