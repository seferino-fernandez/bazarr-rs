use bazarr_core::models::{AsSent, SystemHealthIssue, SystemRelease, SystemStatus};

use crate::test_support::sent;

use super::info::{
    health_rows, release_rows, render_badges_detail, render_status_detail, signalr_label,
    status_csv,
};

fn issues() -> Vec<AsSent<SystemHealthIssue>> {
    sent(&[
        SystemHealthIssue {
            object: Some("/tv/Show".to_string()),
            issue: Some("not accessible".to_string()),
        },
        SystemHealthIssue {
            object: Some(String::new()),
            issue: Some(String::new()),
        },
    ])
}

fn releases() -> Vec<AsSent<SystemRelease>> {
    sent(&[SystemRelease {
        body: Some(Vec::new()),
        name: Some("v1.6.0".to_string()),
        date: Some(String::new()),
        prerelease: Some(true),
        current: Some(false),
    }])
}

fn sample() -> SystemStatus {
    SystemStatus {
        bazarr_version: Some("1.6.0".to_string()),
        package_version: Some("v1.6.0-ls354 by linuxserver.io".to_string()),
        sonarr_version: Some("4.0.19.2979".to_string()),
        radarr_version: Some("6.2.1.10461".to_string()),
        operating_system: Some("Linux-7.0.12+deb13-amd64-x86_64-with-glibc2.36".to_string()),
        python_version: Some("3.12.13".to_string()),
        database_engine: Some("Postgresql 18.4".to_string()),
        database_migration: Some("df76a4410347".to_string()),
        bazarr_directory: Some("/app/bazarr/bin".to_string()),
        bazarr_config_directory: Some("/config".to_string()),
        start_time: Some(1_783_199_931.919_142_7),
        timezone: Some("America/Phoenix".to_string()),
        cpu_cores: Some(18),
    }
}

#[test]
fn detail_renders_groups_labels_and_no_ansi_without_color() {
    let out = render_status_detail(&sample(), false);
    assert!(!out.contains('\u{1b}'), "no ANSI when color is off: {out}");
    assert!(out.starts_with("Bazarr   v1.6.0"), "title + badge: {out}");
    assert!(out.contains("Integrations"), "integrations heading: {out}");
    assert!(out.contains("Paths"), "paths heading: {out}");
    assert!(out.contains("Build"), "build heading: {out}");
    assert!(out.contains("Runtime"), "runtime label: {out}");
    assert!(out.contains("Python 3.12.13"), "runtime value: {out}");
    assert!(out.contains("Sonarr"), "sonarr label: {out}");
    assert!(out.contains("Started"), "started label: {out}");
    assert!(out.contains("x86_64-with-glibc2.36"), "verbatim OS: {out}");
    assert!(!out.contains("1783199931"), "epoch not raw in card: {out}");
}

#[test]
fn detail_badge_shows_one_v_when_bazarr_already_prefixes_the_version() {
    let mut s = sample();
    s.bazarr_version = Some("v1.6.0".to_string());
    let out = render_status_detail(&s, false);
    assert!(
        out.starts_with("Bazarr   v1.6.0\n"),
        "one v in badge: {out}"
    );
}

#[test]
fn detail_omits_absent_cpu_cores() {
    let mut s = sample();
    s.cpu_cores = None;
    let out = render_status_detail(&s, false);
    assert!(
        !out.contains("CPU cores"),
        "absent cpu cores omitted: {out}"
    );
}

#[test]
fn csv_output_preserved_headers_raw_epoch_and_unknown() {
    let (headers, row) = status_csv(&sample());
    assert_eq!(
        headers,
        [
            "Bazarr version",
            "Package version",
            "Sonarr version",
            "Radarr version",
            "Operating system",
            "Python version",
            "Database engine",
            "Database migration",
            "Bazarr directory",
            "Config directory",
            "Start time",
            "Timezone",
            "CPU cores",
        ]
    );
    assert_eq!(row.len(), 13);
    assert_eq!(row[10], sample().start_time.unwrap().to_string());
    assert!(
        !row[10].contains('-'),
        "raw epoch, not a formatted datetime: {}",
        row[10]
    );

    let mut absent = sample();
    absent.cpu_cores = None;
    let (_, row_absent) = status_csv(&absent);
    assert_eq!(row_absent[12], "unknown");
}

#[test]
fn health_rows_map_object_and_issue() {
    let issues: Vec<AsSent<SystemHealthIssue>> = sent(&[SystemHealthIssue {
        object: Some("/tv/Show".to_string()),
        issue: Some("not accessible".to_string()),
    }]);
    let rows = health_rows(&issues);
    assert_eq!(
        rows,
        vec![["/tv/Show".to_string(), "not accessible".to_string()]]
    );
}

#[test]
fn release_rows_render_flags_as_yes_no() {
    let releases: Vec<AsSent<SystemRelease>> = sent(&[SystemRelease {
        body: Some(vec!["note".to_string()]),
        name: Some("v1.6.0".to_string()),
        date: Some("2026-01-15".to_string()),
        prerelease: Some(false),
        current: Some(true),
    }]);
    let rows = release_rows(&releases);
    assert_eq!(
        rows,
        vec![[
            "v1.6.0".to_string(),
            "2026-01-15".to_string(),
            "No".to_string(),
            "Yes".to_string(),
        ]]
    );
}

#[test]
fn signalr_label_maps_states() {
    assert_eq!(signalr_label("LIVE"), "Live");
    assert_eq!(signalr_label("DOWN"), "Down");
    assert_eq!(signalr_label(""), "Connected");
    let unknown = String::from("Reconnecting");
    assert_eq!(signalr_label(&unknown), unknown);
    assert!(std::ptr::eq(signalr_label(&unknown), unknown.as_str()));
}

#[test]
fn badges_detail_shows_counts_and_signalr() {
    let b = bazarr_core::models::Badges {
        episodes: Some(3),
        movies: Some(1),
        providers: Some(0),
        status: Some(2),
        sonarr_signalr: Some("LIVE".to_string()),
        radarr_signalr: Some("DOWN".to_string()),
        announcements: Some(0),
    };
    let out = render_badges_detail(&b, false);
    assert!(!out.contains('\u{1b}'), "no ANSI when color off: {out}");
    assert!(out.contains("Wanted episodes"), "count label: {out}");
    assert!(out.contains("Health issues"), "health label: {out}");
    assert!(out.contains("SignalR"), "signalr heading: {out}");
    assert!(out.contains("Live"), "sonarr live: {out}");
    assert!(out.contains("Down"), "radarr down: {out}");
}

#[test]
fn list_rows_keep_empty_and_absent_fields_as_empty_cells() {
    assert_eq!(
        health_rows(&issues()),
        vec![["/tv/Show", "not accessible"], ["", ""]]
    );
    assert_eq!(release_rows(&releases()), vec![["v1.6.0", "", "Yes", "No"]]);
}
