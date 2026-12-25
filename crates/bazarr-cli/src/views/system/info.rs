//! The views of the singleton `system` reads: status, health, ping,
//! releases and badges.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system;
use bazarr_core::models::{AsSent, Badges, Ping, SystemHealthIssue, SystemRelease, SystemStatus};

use crate::output::Outcome;
use crate::output::detail::{DetailView, push_field};
use crate::output::{self, ListView, format};
use crate::views::View;

/// The detail of `system status` and its `status` shortcut.
impl View for system::GetSystemStatus {
    fn outcome(output: AsSent<SystemStatus>, _params: &NoArgs) -> Outcome {
        Outcome::detail(
            output,
            |status| status_csv(status),
            |status, color| render_status_detail(status, color),
        )
    }
}

const HEALTH_HEADERS: [&str; 2] = ["Object", "Issue"];

const HEALTH_VIEW: ListView<[AsSent<SystemHealthIssue>], 2> = ListView {
    headers: HEALTH_HEADERS,
    rows: health_rows,
    empty: "No health issues.",
};

impl View for system::ListSystemHealthIssues {
    fn outcome(output: Vec<AsSent<SystemHealthIssue>>, _params: &NoArgs) -> Outcome {
        Outcome::list(&HEALTH_VIEW, output, |items| items)
    }
}

pub(super) fn health_rows(issues: &[AsSent<SystemHealthIssue>]) -> Vec<[String; 2]> {
    issues
        .iter()
        .map(|issue| {
            [
                output::cell(issue.object.as_ref()),
                output::cell(issue.issue.as_ref()),
            ]
        })
        .collect()
}

impl View for system::PingSystem {
    fn outcome(output: AsSent<Ping>, _params: &NoArgs) -> Outcome {
        Outcome::detail(
            output,
            |ping| (["Status"], vec![output::cell(ping.status.as_ref())]),
            |ping, _| output::cell(ping.status.as_ref()),
        )
    }
}

const RELEASE_HEADERS: [&str; 4] = ["Name", "Date", "Pre-release", "Current"];

const RELEASE_VIEW: ListView<[AsSent<SystemRelease>], 4> = ListView {
    headers: RELEASE_HEADERS,
    rows: release_rows,
    empty: "No releases.",
};

impl View for system::ListSystemReleases {
    fn outcome(output: Vec<AsSent<SystemRelease>>, _params: &NoArgs) -> Outcome {
        Outcome::list(&RELEASE_VIEW, output, |items| items)
    }
}

pub(super) fn release_rows(releases: &[AsSent<SystemRelease>]) -> Vec<[String; 4]> {
    releases
        .iter()
        .map(|r| {
            [
                output::cell(r.name.as_ref()),
                output::cell(r.date.as_ref()),
                output::bool_label(r.prerelease).to_string(),
                output::bool_label(r.current).to_string(),
            ]
        })
        .collect()
}

const BADGE_HEADERS: [&str; 7] = [
    "Episodes",
    "Movies",
    "Providers",
    "Health",
    "Announcements",
    "Sonarr",
    "Radarr",
];

impl View for system::GetSystemBadges {
    fn outcome(output: AsSent<Badges>, _params: &NoArgs) -> Outcome {
        Outcome::detail(
            output,
            |badges| (BADGE_HEADERS, badges_row(badges)),
            |badges, color| render_badges_detail(badges, color),
        )
    }
}

/// Human label for a `SignalR` state. `""` means connected with the live badge
/// hidden, so it renders as `Connected` rather than being dropped as empty.
pub(super) fn signalr_label(state: &str) -> &str {
    match state {
        "LIVE" => "Live",
        "DOWN" => "Down",
        "" => "Connected",
        other => other,
    }
}

pub(super) fn badges_row(b: &Badges) -> Vec<String> {
    vec![
        output::cell(b.episodes.as_ref()),
        output::cell(b.movies.as_ref()),
        output::cell(b.providers.as_ref()),
        output::cell(b.status.as_ref()),
        output::cell(b.announcements.as_ref()),
        output::cell(b.sonarr_signalr.as_ref()),
        output::cell(b.radarr_signalr.as_ref()),
    ]
}

pub(super) fn render_badges_detail(b: &Badges, color: bool) -> String {
    let mut view = DetailView::new("Badges");
    let mut counts: Vec<(String, String)> = Vec::new();
    push_field(
        &mut counts,
        "Wanted episodes",
        output::cell(b.episodes.as_ref()),
    );
    push_field(
        &mut counts,
        "Wanted movies",
        output::cell(b.movies.as_ref()),
    );
    push_field(
        &mut counts,
        "Throttled providers",
        output::cell(b.providers.as_ref()),
    );
    push_field(
        &mut counts,
        "Health issues",
        output::cell(b.status.as_ref()),
    );
    push_field(
        &mut counts,
        "Announcements",
        output::cell(b.announcements.as_ref()),
    );
    if !counts.is_empty() {
        view.fields(None, counts);
    }

    let mut signalr: Vec<(String, String)> = Vec::new();
    push_field(
        &mut signalr,
        "Sonarr",
        b.sonarr_signalr
            .as_deref()
            .map_or_default(signalr_label)
            .to_owned(),
    );
    push_field(
        &mut signalr,
        "Radarr",
        b.radarr_signalr
            .as_deref()
            .map_or_default(signalr_label)
            .to_owned(),
    );
    if !signalr.is_empty() {
        view.fields(Some("SignalR"), signalr);
    }

    view.render(color)
}

/// Formats [`SystemStatus`] as flat CSV headers and values, using a raw-float
/// `start_time` and `unknown` for an absent CPU-core count.
pub(super) fn status_csv(s: &SystemStatus) -> ([&'static str; 13], Vec<String>) {
    let headers = [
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
    ];
    let cpu_cores = s
        .cpu_cores
        .map_or_else(|| "unknown".to_string(), |cores| cores.to_string());
    let row = vec![
        output::cell(s.bazarr_version.as_ref()),
        output::cell(s.package_version.as_ref()),
        output::cell(s.sonarr_version.as_ref()),
        output::cell(s.radarr_version.as_ref()),
        output::cell(s.operating_system.as_ref()),
        output::cell(s.python_version.as_ref()),
        output::cell(s.database_engine.as_ref()),
        output::cell(s.database_migration.as_ref()),
        output::cell(s.bazarr_directory.as_ref()),
        output::cell(s.bazarr_config_directory.as_ref()),
        output::cell(s.start_time.as_ref()),
        output::cell(s.timezone.as_ref()),
        cpu_cores,
    ];
    (headers, row)
}

/// Renders the grouped `status` detail card: a `Bazarr` title with the version
/// badge, the main group, then Integrations, Paths, and Build. Empty fields are
/// omitted via [`push_field`], so a group with no present values renders nothing.
pub(super) fn render_status_detail(s: &SystemStatus, color: bool) -> String {
    let mut view = DetailView::new("Bazarr");
    if let Some(version) = s.bazarr_version.as_deref().filter(|v| !v.is_empty()) {
        // Bazarr sends `v1.6.0`, but a bare `1.6.0` still gets its prefix.
        let bare = version.strip_prefix('v').unwrap_or(version);
        view.badge(format!("v{bare}"));
    }

    let mut main: Vec<(String, String)> = Vec::new();
    let runtime = s
        .python_version
        .as_deref()
        .filter(|v| !v.is_empty())
        .map_or_default(|v| format!("Python {v}"));
    push_field(&mut main, "Runtime", runtime);
    push_field(&mut main, "OS", output::cell(s.operating_system.as_ref()));
    push_field(
        &mut main,
        "Database",
        output::cell(s.database_engine.as_ref()),
    );
    push_field(
        &mut main,
        "Package",
        output::cell(s.package_version.as_ref()),
    );
    if let Some(cores) = s.cpu_cores {
        push_field(&mut main, "CPU cores", cores.to_string());
    }
    if !main.is_empty() {
        view.fields(None, main);
    }

    let mut integrations: Vec<(String, String)> = Vec::new();
    push_field(
        &mut integrations,
        "Sonarr",
        output::cell(s.sonarr_version.as_ref()),
    );
    push_field(
        &mut integrations,
        "Radarr",
        output::cell(s.radarr_version.as_ref()),
    );
    if !integrations.is_empty() {
        view.fields(Some("Integrations"), integrations);
    }

    let mut paths: Vec<(String, String)> = Vec::new();
    push_field(
        &mut paths,
        "Config",
        output::cell(s.bazarr_config_directory.as_ref()),
    );
    push_field(&mut paths, "App", output::cell(s.bazarr_directory.as_ref()));
    if !paths.is_empty() {
        view.fields(Some("Paths"), paths);
    }

    let mut build: Vec<(String, String)> = Vec::new();
    push_field(
        &mut build,
        "Migration",
        output::cell(s.database_migration.as_ref()),
    );
    push_field(
        &mut build,
        "Started",
        s.start_time
            .map_or_default(|time| format::started_at(time, s.timezone.as_deref())),
    );
    push_field(&mut build, "Timezone", output::cell(s.timezone.as_ref()));
    if !build.is_empty() {
        view.fields(Some("Build"), build);
    }

    view.render(color)
}
