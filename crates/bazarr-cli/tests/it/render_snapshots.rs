//! Snapshots of every leaf command's output in table, CSV and JSON.
//!
//! A list renders a populated and an empty answer, a detail a populated one,
//! and a write its receipt. Errors render a missing record, a refused
//! connection and a failed webhook check. Each snapshot is stdout, an end
//! marker, stderr, an end marker and the exit code; the markers keep trailing
//! newlines and spaces visible, which insta would otherwise trim.

use std::collections::BTreeSet;

use bazarr_catalog::cli::{CliArgs, CliOperation};
use bazarr_catalog::{Visitor, visit};
use bazarr_core::Method;
use bazarr_core::testing::{Canned, fixtures};
use serde_json::Value;

use crate::common::{MemoryBazarr, Run, SubtitleFile, spawn};

const FORMATS: [&str; 3] = ["table", "csv", "json"];
const MARKER: char = '␄';

/// One request a read sends and the recorded body Bazarr answers it with.
struct Reply {
    method: Method,
    route: &'static str,
    body: &'static str,
}

const fn get(route: &'static str, body: &'static str) -> Reply {
    Reply {
        method: Method::GET,
        route,
        body,
    }
}

/// What a leaf renders, and so which snapshots it has.
enum Shape {
    /// Rows, rendered from a populated and from an empty answer.
    List(Reply),
    /// One record, rendered from a populated answer.
    Detail(Reply),
    /// A receipt, from Bazarr answering every request with no content.
    Write,
}

/// One leaf command line and what it renders.
struct Case {
    leaf: &'static str,
    args: Vec<String>,
    shape: Shape,
}

/// `extra` is the arguments after the leaf's path, split at whitespace.
fn case(leaf: &'static str, extra: &str, shape: Shape) -> Case {
    let args = leaf
        .split(' ')
        .chain(extra.split_whitespace())
        .map(str::to_owned)
        .collect();
    Case { leaf, args, shape }
}

fn list(leaf: &'static str, extra: &str, reply: Reply) -> Case {
    case(leaf, extra, Shape::List(reply))
}

fn detail(leaf: &'static str, extra: &str, reply: Reply) -> Case {
    case(leaf, extra, Shape::Detail(reply))
}

fn write(leaf: &'static str, extra: &str) -> Case {
    let mut write = case(leaf, extra, Shape::Write);
    // Destructive writes refuse to run without a terminal unless confirmed.
    write.args.insert(0, "--yes".to_owned());
    write
}

impl Case {
    /// Uploads the file at `path`, which may contain whitespace.
    fn file(mut self, path: &str) -> Self {
        self.args.extend(["--file".to_owned(), path.to_owned()]);
        self
    }
}

/// `body` with every list in it emptied and its total set to zero: the
/// answer Bazarr gives when nothing matches.
fn emptied(body: &str) -> String {
    fn empty(value: Value, depth: u8) -> Value {
        match value {
            Value::Array(_) => Value::Array(Vec::new()),
            Value::Object(members) if depth < 2 => Value::Object(
                members
                    .into_iter()
                    .map(|(key, member)| {
                        let member = if key == "total" {
                            Value::from(0)
                        } else {
                            empty(member, depth.saturating_add(1))
                        };
                        (key, member)
                    })
                    .collect(),
            ),
            other @ (Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_)) => other,
        }
    }
    empty(serde_json::from_str(body).unwrap(), 0).to_string()
}

/// The snapshot of one run: stdout, stderr and the exit code.
fn capture(name: &str, run: &Run) -> String {
    assert!(
        !run.stdout.contains('\r') && !run.stderr.contains('\r'),
        "{name} wrote a carriage return"
    );
    format!(
        "{}{MARKER}\n{}{MARKER}\nexit {}\n",
        run.stdout,
        run.stderr,
        run.code()
            .map_or_else(|| "by signal".to_owned(), |code| code.to_string())
    )
}

fn snapshot_name(leaf: &str, state: &str, format: &str) -> String {
    format!("{}_{state}_{format}", leaf.replace([' ', '-'], "_"))
}

/// Runs `case` in every format against a Bazarr answering as `states` say,
/// and snapshots each run.
async fn render(case: &Case) {
    let args: Vec<&str> = case.args.iter().map(String::as_str).collect();
    let states: Vec<(&str, MemoryBazarr)> = match &case.shape {
        Shape::List(reply) => vec![
            ("populated", answering(reply, Canned::ok(reply.body))),
            ("empty", answering(reply, Canned::ok(emptied(reply.body)))),
        ],
        Shape::Detail(reply) => vec![("populated", answering(reply, Canned::ok(reply.body)))],
        Shape::Write => vec![("receipt", write_target(case.leaf, &args).await)],
    };
    for (state, bazarr) in states {
        for format in FORMATS {
            let name = snapshot_name(case.leaf, state, format);
            let run = bazarr.run(format, &args).await;
            insta::assert_snapshot!(name.clone(), capture(&name, &run));
        }
    }
}

fn answering(reply: &Reply, response: Canned) -> MemoryBazarr {
    MemoryBazarr::with_response(reply.method.clone(), reply.route, response)
}

/// A Bazarr answering every request the write `leaf` sends with no
/// content, found by running it once against a Bazarr that knows no route.
async fn write_target(leaf: &str, args: &[&str]) -> MemoryBazarr {
    let probe = MemoryBazarr::new();
    drop(probe.run("json", args).await);
    let requests = probe.requests();
    assert!(!requests.is_empty(), "{leaf} sent no request");
    let bazarr = MemoryBazarr::new();
    for request in &requests {
        assert_ne!(request.method, Method::GET, "{leaf} reads before writing");
        let route: &'static str = Box::leak(request.route.clone().into_boxed_str());
        bazarr.respond(request.method.clone(), route, Canned::no_content());
    }
    bazarr
}

/// Every leaf command, with the arguments it runs with and its shape.
fn cases(upload: &str) -> Vec<Case> {
    let mut cases = system_cases();
    cases.extend(settings_cases());
    cases.extend(library_cases());
    cases.extend(subtitle_cases(upload));
    cases
}

fn system_cases() -> Vec<Case> {
    let status = || get("/api/system/status", fixtures::SYSTEM_STATUS);
    vec![
        detail("status", "", status()),
        detail("system status", "", status()),
        list(
            "system health",
            "",
            get("/api/system/health", fixtures::SYSTEM_HEALTH),
        ),
        detail(
            "system ping",
            "",
            get("/api/system/ping", fixtures::SYSTEM_PING),
        ),
        list(
            "system releases",
            "",
            get("/api/system/releases", fixtures::SYSTEM_RELEASES),
        ),
        detail("system badges", "", get("/api/badges", fixtures::BADGES)),
        list(
            "system tasks list",
            "",
            get("/api/system/tasks", fixtures::SYSTEM_TASKS),
        ),
        write("system tasks run", "update_series"),
        list(
            "system logs list",
            "",
            get("/api/system/logs", fixtures::SYSTEM_LOGS),
        ),
        write("system logs clear", ""),
        list(
            "system jobs list",
            "",
            get("/api/system/jobs", fixtures::SYSTEM_JOBS),
        ),
        write("system jobs force-start", "5"),
        write("system jobs move-top", "5"),
        write("system jobs move-bottom", "5"),
        write("system jobs empty", "failed"),
        write("system jobs delete", "5"),
        list(
            "system backups list",
            "",
            get("/api/system/backups", fixtures::SYSTEM_BACKUPS),
        ),
        write("system backups create", ""),
        write("system backups delete", "bazarr_backup_v1.zip"),
        list(
            "system announcements list",
            "",
            get("/api/system/announcements", fixtures::SYSTEM_ANNOUNCEMENTS),
        ),
        write("system announcements dismiss", "abc123"),
    ]
}

fn settings_cases() -> Vec<Case> {
    let webhook = Reply {
        method: Method::POST,
        route: "/api/system/webhooks/test",
        body: fixtures::WEBHOOK_TEST_SUCCESS,
    };
    vec![
        detail("system webhooks test", "", webhook),
        list(
            "system filesystem browse",
            "",
            get("/api/files", fixtures::DIRECTORY_ENTRIES),
        ),
        list(
            "languages list",
            "",
            get("/api/system/languages", fixtures::SYSTEM_LANGUAGES),
        ),
        list(
            "profiles list",
            "",
            get(
                "/api/system/languages/profiles",
                fixtures::LANGUAGE_PROFILES,
            ),
        ),
        list(
            "providers list",
            "",
            get("/api/providers", fixtures::PROVIDERS_STATUS),
        ),
        write("providers reset", ""),
        list(
            "history stats",
            "",
            get("/api/history/stats", fixtures::HISTORY_STATS),
        ),
    ]
}

fn library_cases() -> Vec<Case> {
    let search = || get("/api/system/searches", fixtures::SYSTEM_SEARCH);
    let blacklisted = "--provider opensubtitlescom --subs-id 998 --language";
    vec![
        list("search", "breaking", search()),
        list("library search", "breaking", search()),
        list("series list", "", get("/api/series", fixtures::SERIES_PAGE)),
        list("movies list", "", get("/api/movies", fixtures::MOVIES_PAGE)),
        list(
            "series tags list",
            "",
            get("/api/series/tags", fixtures::TAGS),
        ),
        list(
            "movies tags list",
            "",
            get("/api/movies/tags", fixtures::TAGS),
        ),
        list(
            "episodes list",
            "--series-id 1",
            get("/api/episodes", fixtures::EPISODES),
        ),
        list(
            "episodes wanted list",
            "",
            get("/api/episodes/wanted", fixtures::EPISODES_WANTED_PAGE),
        ),
        list(
            "movies wanted list",
            "",
            get("/api/movies/wanted", fixtures::MOVIES_WANTED_PAGE),
        ),
        list(
            "episodes blacklist list",
            "",
            get("/api/episodes/blacklist", fixtures::EPISODES_BLACKLIST),
        ),
        list(
            "movies blacklist list",
            "",
            get("/api/movies/blacklist", fixtures::MOVIES_BLACKLIST),
        ),
        list(
            "episodes history list",
            "",
            get("/api/episodes/history", fixtures::EPISODES_HISTORY_PAGE),
        ),
        list(
            "movies history list",
            "",
            get("/api/movies/history", fixtures::MOVIES_HISTORY_PAGE),
        ),
        write("series scan-disk", "12"),
        write("movies scan-disk", "7"),
        write("series search-missing", "12"),
        write("movies search-missing", "7"),
        write("series sync", "12"),
        write("movies sync", "7"),
        write("series search-wanted", ""),
        write("movies search-wanted", ""),
        write("series set-profile", "--profile-id 4 12 13"),
        write("movies set-profile", "--profile-id 4 7"),
        write("series clear-profile", "12"),
        write("movies clear-profile", "7 8"),
        write(
            "episodes blacklist add",
            &format!("345 --series-id 12 {blacklisted} en --path /tv/Show/S01E01.en.srt"),
        ),
        write(
            "movies blacklist add",
            &format!("7 {blacklisted} fr --path /movies/Film/Film.fr.srt"),
        ),
        write("episodes blacklist delete", "--all"),
        write(
            "movies blacklist delete",
            "--provider opensubtitlescom --subs-id 998",
        ),
    ]
}

fn subtitle_cases(upload: &str) -> Vec<Case> {
    let episode = "345 --series-id 12";
    let episode_file = "--type episode --id 345 --language en --path /tv/Show/S01E01.en.srt";
    let movie_file = "--language fr --path /movies/Film/Film.fr.srt";
    let grab = "--provider opensubtitlescom --subtitle 998";
    vec![
        list(
            "episodes subtitles search",
            "345",
            get(
                "/api/providers/episodes",
                fixtures::PROVIDERS_SEARCH_EPISODE,
            ),
        ),
        list(
            "movies subtitles search",
            "7",
            get("/api/providers/movies", fixtures::PROVIDERS_SEARCH_MOVIE),
        ),
        write("episodes subtitles grab", &format!("{episode} {grab}")),
        write("movies subtitles grab", &format!("7 {grab}")),
        write(
            "episodes subtitles download",
            &format!("{episode} --language en"),
        ),
        write("movies subtitles download", "7 --language fr"),
        write(
            "episodes subtitles delete",
            &format!("{episode} --language en --path /tv/Show/S01E01.en.srt"),
        ),
        write("movies subtitles delete", &format!("7 {movie_file}")),
        write(
            "episodes subtitles upload",
            &format!("{episode} --language en"),
        )
        .file(upload),
        write("movies subtitles upload", "7 --language fr").file(upload),
        write("subtitles sync", episode_file),
        write(
            "subtitles translate",
            "--type movie --id 7 --language de --path /movies/Film/Film.fr.srt",
        ),
        write(
            "subtitles extract",
            "--type episode --id 345 --subtitles-id 2 --language en",
        ),
        write(
            "subtitles apply-mod",
            &format!("remove_HI --type movie --id 7 {movie_file}"),
        ),
        list(
            "subtitles cues list",
            "--path /tv/Show/S01E01.en.srt",
            get("/api/subtitles/contents", fixtures::SUBTITLES_CONTENTS),
        ),
        list(
            "subtitles tracks list",
            "--subtitles-path /tv/Show/S01E01.en.srt --episode-id 345",
            get("/api/subtitles", fixtures::SUBTITLES_TRACKS),
        ),
        detail(
            "subtitles guess-info",
            "--filename Show.S01E01.en.srt",
            get("/api/subtitles/info", fixtures::SUBTITLES_INFO),
        ),
    ]
}

/// The path of every leaf the catalogue gives the CLI, shortcuts included.
fn catalogue_leaves() -> BTreeSet<String> {
    struct Leaves(BTreeSet<String>);
    impl Visitor for Leaves {
        fn cli<O: CliOperation, A: CliArgs<O>>(&mut self, path: &'static [&'static str]) {
            self.0.insert(path.join(" "));
            if let Some(shortcut) = O::SPEC.cli.and_then(|face| face.shortcut) {
                self.0.insert(shortcut.name.to_owned());
            }
        }
    }
    let mut leaves = Leaves(BTreeSet::new());
    visit(&mut leaves);
    leaves.0
}

#[tokio::test(flavor = "multi_thread")]
async fn every_leaf_renders_each_format() {
    let upload = SubtitleFile::new(
        "Show.S01E01.en.srt",
        "1\n00:00:01,000 --> 00:00:02,000\nhi\n",
    );
    let upload = upload.path().to_str().unwrap().to_owned();
    for case in cases(&upload) {
        render(&case).await;
    }
}

/// Adds an unknown field to every object in `value`.
fn with_future_field(value: &mut Value) {
    match value {
        Value::Object(members) => {
            members.values_mut().for_each(with_future_field);
            members.insert("futureField".to_owned(), Value::Null);
        }
        Value::Array(items) => items.iter_mut().for_each(with_future_field),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns the records of a body or of an output, without their envelope.
fn records(json: &Value) -> &Value {
    json.get("data").unwrap_or(json)
}

#[tokio::test(flavor = "multi_thread")]
async fn every_read_prints_the_json_bazarr_sent() {
    for case in cases("upload.srt") {
        let (Shape::List(reply) | Shape::Detail(reply)) = case.shape else {
            continue;
        };
        let mut body: Value = serde_json::from_str(reply.body).unwrap();
        with_future_field(&mut body);
        let bazarr = MemoryBazarr::with_response(reply.method, reply.route, Canned::json(&body));
        let args: Vec<&str> = case.args.iter().map(String::as_str).collect();
        let printed = bazarr.run("json", &args).await.json();
        // Compared as text, so the order of the keys counts too.
        assert_eq!(
            records(&printed).to_string(),
            records(&body).to_string(),
            "{}",
            case.leaf
        );
    }
}

#[test]
fn every_catalogue_leaf_has_one_render_case() {
    let cases = cases("upload.srt");
    let covered: BTreeSet<String> = cases.iter().map(|case| case.leaf.to_owned()).collect();
    assert_eq!(covered.len(), cases.len(), "a leaf has two render cases");
    let leaves = catalogue_leaves();
    let missing: Vec<_> = leaves.difference(&covered).collect();
    let unknown: Vec<_> = covered.difference(&leaves).collect();
    assert!(
        missing.is_empty(),
        "leaves without a render case: {missing:?}"
    );
    assert!(unknown.is_empty(), "render cases for no leaf: {unknown:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_record_renders_in_each_format() {
    let bazarr = MemoryBazarr::with_response(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(404.try_into().unwrap(), "Not Found"),
    );
    for format in FORMATS {
        let name = snapshot_name("system backups delete", "not_found", format);
        let run = bazarr
            .run(
                format,
                &[
                    "--yes",
                    "system",
                    "backups",
                    "delete",
                    "bazarr_backup_v1.zip",
                ],
            )
            .await;
        insta::assert_snapshot!(name.clone(), capture(&name, &run));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_webhook_check_renders_in_each_format() {
    let bazarr = MemoryBazarr::with_response(
        Method::POST,
        "/api/system/webhooks/test",
        Canned::ok(fixtures::WEBHOOK_TEST_FAILED),
    );
    for format in FORMATS {
        let name = snapshot_name("system webhooks test", "failed", format);
        let run = bazarr.run(format, &["system", "webhooks", "test"]).await;
        insta::assert_snapshot!(name.clone(), capture(&name, &run));
    }
}

/// The real binary, with a cleared environment, reports a Bazarr nothing
/// listens on.
#[test]
fn the_binary_reports_a_refused_connection() {
    let run = spawn("table", &["status"], &[]);
    insta::assert_snapshot!(
        "status_connection_refused_table",
        capture("status_connection_refused_table", &run)
    );
}
