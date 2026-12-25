//! Every list tool's paging and its output schema: each result, compact or
//! verbose, validates against the schema the tool advertises.

use std::collections::BTreeSet;

use bazarr_core::Method;
use bazarr_core::testing::{InMemory, fixtures};
use serde_json::{Value, json};

use crate::test_support::{ToolHarness, tools_over};

/// Returns the body of the shared core fixture `name`.
fn fixture(name: &str) -> &'static str {
    fixtures::ALL
        .iter()
        .find(|fixture| fixture.name == name)
        .unwrap_or_else(|| panic!("no fixture {name}"))
        .body
}

/// One call of every list tool, as `(tool, arguments, route, fixture)`.
const LIST_CALLS: &[(&str, &str, &str, &str)] = &[
    (
        "bazarr_list_system_health_issues",
        "{}",
        "/api/system/health",
        "system_health",
    ),
    (
        "bazarr_list_system_releases",
        "{}",
        "/api/system/releases",
        "system_releases",
    ),
    (
        "bazarr_list_system_tasks",
        "{}",
        "/api/system/tasks",
        "system_tasks",
    ),
    (
        "bazarr_list_system_logs",
        "{}",
        "/api/system/logs",
        "system_logs",
    ),
    (
        "bazarr_list_system_jobs",
        "{}",
        "/api/system/jobs",
        "system_jobs",
    ),
    (
        "bazarr_list_system_backups",
        "{}",
        "/api/system/backups",
        "system_backups",
    ),
    (
        "bazarr_list_system_announcements",
        "{}",
        "/api/system/announcements",
        "system_announcements",
    ),
    (
        "bazarr_browse_system_filesystem",
        "{}",
        "/api/files",
        "directory_entries",
    ),
    (
        "bazarr_list_languages",
        "{}",
        "/api/system/languages",
        "system_languages",
    ),
    (
        "bazarr_list_language_profiles",
        "{}",
        "/api/system/languages/profiles",
        "language_profiles",
    ),
    (
        "bazarr_list_library",
        r#"{"media_type": "series"}"#,
        "/api/series",
        "series_page",
    ),
    (
        "bazarr_list_library",
        r#"{"media_type": "movie"}"#,
        "/api/movies",
        "movies_page",
    ),
    (
        "bazarr_list_episodes",
        r#"{"series_ids": [1]}"#,
        "/api/episodes",
        "episodes",
    ),
    (
        "bazarr_list_tags",
        r#"{"media_type": "series"}"#,
        "/api/series/tags",
        "tags",
    ),
    (
        "bazarr_search_library",
        r#"{"query": "breaking"}"#,
        "/api/system/searches",
        "system_search",
    ),
    (
        "bazarr_list_wanted",
        r#"{"media_type": "episode"}"#,
        "/api/episodes/wanted",
        "episodes_wanted_page",
    ),
    (
        "bazarr_list_wanted",
        r#"{"media_type": "movie"}"#,
        "/api/movies/wanted",
        "movies_wanted_page",
    ),
    (
        "bazarr_list_history",
        r#"{"media_type": "episode"}"#,
        "/api/episodes/history",
        "episodes_history_page",
    ),
    (
        "bazarr_list_history",
        r#"{"media_type": "movie"}"#,
        "/api/movies/history",
        "movies_history_page",
    ),
    (
        "bazarr_list_blacklist",
        r#"{"media_type": "episode"}"#,
        "/api/episodes/blacklist",
        "episodes_blacklist",
    ),
    (
        "bazarr_list_blacklist",
        r#"{"media_type": "movie"}"#,
        "/api/movies/blacklist",
        "movies_blacklist",
    ),
    (
        "bazarr_list_providers",
        "{}",
        "/api/providers",
        "providers_status",
    ),
    (
        "bazarr_search_subtitles",
        r#"{"media_type": "episode", "id": 1}"#,
        "/api/providers/episodes",
        "providers_search_episode",
    ),
    (
        "bazarr_guess_subtitles_info",
        r#"{"filenames": ["Show.S01E02.en.srt"]}"#,
        "/api/subtitles/info",
        "subtitles_info",
    ),
];

/// The tools that take `page_size`: every list tool.
fn paged_tools() -> BTreeSet<String> {
    tools_over(&InMemory::new())
        .all_tools
        .iter()
        .filter(|tool| {
            tool.input_schema
                .get("properties")
                .and_then(|properties| properties.get("page_size"))
                .is_some()
        })
        .map(|tool| tool.name.to_string())
        .collect()
}

/// Returns whether `tool` can return whole records on request.
fn takes_verbose(tool: &str) -> bool {
    tools_over(&InMemory::new())
        .all_tools
        .iter()
        .any(|advertised| {
            advertised.name == tool
                && advertised.input_schema["properties"]
                    .get("verbose")
                    .is_some()
        })
}

/// The schema `tool` advertises for its output.
fn output_schema(tool: &str) -> Value {
    let tools = tools_over(&InMemory::new());
    let advertised = tools
        .all_tools
        .iter()
        .find(|advertised| advertised.name == tool)
        .unwrap_or_else(|| panic!("{tool} is advertised"));
    let schema = advertised
        .output_schema
        .as_ref()
        .unwrap_or_else(|| panic!("{tool} has an output schema"));
    Value::Object(schema.as_ref().clone())
}

/// Calls `tool` with `arguments` against `fixture` served on `route`.
async fn call(tool: &str, arguments: Value, route: &'static str, fixture_name: &str) -> Value {
    let harness = ToolHarness::start();
    harness.respond_fixture(Method::GET, route, fixture(fixture_name));
    harness.call(tool, arguments).await.structured().clone()
}

#[test]
fn every_paged_tool_has_a_list_call() {
    let called: BTreeSet<String> = LIST_CALLS
        .iter()
        .map(|(tool, ..)| (*tool).to_owned())
        .collect();
    assert_eq!(called, paged_tools());
}

#[tokio::test]
async fn every_list_result_validates_against_its_output_schema_compact_and_verbose() {
    for (tool, arguments, route, fixture_name) in LIST_CALLS {
        let validator = jsonschema::validator_for(&output_schema(tool))
            .unwrap_or_else(|error| panic!("{tool} output schema compiles: {error}"));
        assert!(
            !validator.is_valid(&json!({"items": "not a list", "count": -1})),
            "{tool}: the output schema must constrain the page"
        );
        let compact_arguments: Value = serde_json::from_str(arguments).unwrap();
        let mut verbose_arguments = compact_arguments.clone();
        if takes_verbose(tool) {
            verbose_arguments["verbose"] = json!(true);
        }
        for sent in [compact_arguments, verbose_arguments] {
            let result = call(tool, sent.clone(), route, fixture_name).await;
            assert!(
                result["count"].as_u64().is_some_and(|count| count > 0),
                "{tool} {sent}: the fixture yields records: {result}"
            );
            let errors: Vec<String> = validator
                .iter_errors(&result)
                .map(|error| format!("{}: {error}", error.instance_path()))
                .collect();
            assert!(
                errors.is_empty(),
                "{tool} {sent} does not match its output schema: {errors:#?}"
            );
        }
    }
}

/// Returns `record` with an unknown field, and with each of its fields in turn
/// set to `null`, and to zero if it is an id.
fn variants(record: &Value) -> Vec<Value> {
    let with = |field: &str, value: Value| {
        let mut changed = record.clone();
        changed[field] = value;
        changed
    };
    let mut variants = vec![with("futureField", json!({"new": null}))];
    for field in record.as_object().unwrap().keys() {
        variants.push(with(field, Value::Null));
        if field.ends_with("Id") {
            variants.push(with(field, json!(0)));
        }
    }
    variants
}

#[tokio::test]
async fn a_whole_record_is_the_json_bazarr_sent_and_matches_the_output_schema() {
    for (tool, arguments, route, fixture_name) in LIST_CALLS {
        let validator = jsonschema::validator_for(&output_schema(tool)).unwrap();
        let mut arguments: Value = serde_json::from_str(arguments).unwrap();
        if takes_verbose(tool) {
            arguments["verbose"] = json!(true);
        }
        let mut body: Value = serde_json::from_str(fixture(fixture_name)).unwrap();
        let pointer = if body.is_array() { "/0" } else { "/data/0" };
        let harness = ToolHarness::start();
        let mut kept = 0;
        for record in variants(body.pointer(pointer).unwrap()) {
            *body.pointer_mut(pointer).unwrap() = record.clone();
            harness.respond_json(Method::GET, route, &body);
            let result = harness.call(tool, arguments.clone()).await;
            if result.is_error() {
                // Bazarr always sends a record's own id, so the client needs it.
                continue;
            }
            kept += 1;
            let result = result.structured();
            assert_eq!(result["items"][0], record, "{tool}");
            assert!(validator.is_valid(result), "{tool}: {record}");
        }
        assert!(kept > 0, "{tool}: some variants decode");
    }
}

#[tokio::test]
async fn a_page_size_out_of_range_is_a_decode_error_before_any_request() {
    for (tool, arguments) in [
        ("bazarr_list_system_logs", json!({"page_size": 0})),
        ("bazarr_list_system_logs", json!({"page_size": 101})),
        (
            "bazarr_list_library",
            json!({"media_type": "series", "page_size": 0}),
        ),
        (
            "bazarr_list_library",
            json!({"media_type": "series", "page_size": 101}),
        ),
        (
            "bazarr_list_history",
            json!({"media_type": "movie", "page": 0}),
        ),
    ] {
        let harness = ToolHarness::start();
        let result = harness.call(tool, arguments.clone()).await;
        harness.expect_no_requests();
        let error = result.error_text();
        assert!(
            error.starts_with("invalid_arguments: page") && error.contains("expected a page"),
            "{tool} {arguments}: {error}"
        );
    }
}

#[tokio::test]
async fn omitted_paging_sends_the_first_page_of_25_upstream() {
    for (tool, arguments, route, fixture_name) in [
        (
            "bazarr_list_library",
            json!({"media_type": "series"}),
            "/api/series",
            "series_page",
        ),
        (
            "bazarr_list_wanted",
            json!({"media_type": "movie"}),
            "/api/movies/wanted",
            "movies_wanted_page",
        ),
        (
            "bazarr_list_history",
            json!({"media_type": "episode"}),
            "/api/episodes/history",
            "episodes_history_page",
        ),
    ] {
        let harness = ToolHarness::start();
        harness.respond_fixture(Method::GET, route, fixture(fixture_name));
        harness.call(tool, arguments).await.structured();
        let requests = harness.recorded_requests();
        assert_eq!(requests.len(), 1, "{tool}");
        assert_eq!(
            requests[0].query,
            [("start", "0".to_owned()), ("length", "25".to_owned())],
            "{tool}"
        );
    }
}
