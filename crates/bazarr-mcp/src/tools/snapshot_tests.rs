//! Snapshots of what a client sees: the tool inventory in every mode, and
//! the envelope of each kind of tool result.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use bazarr_catalog::{Operation, Visitor, visit};
use bazarr_core::Method;
use bazarr_core::testing::{Canned, InMemory, fixtures};
use serde_json::{Value, json};

use crate::config::ConfirmDestructive;
use crate::test_support::{McpConnection, SETTINGS, ToolHarness, modern_request, result_of};
use crate::tools::Settings;

/// Every mode that changes which tools are advertised, by snapshot name.
const MODES: [(&str, Settings); 2] = [
    ("default", SETTINGS),
    (
        "read_only",
        Settings {
            read_only: true,
            ..SETTINGS
        },
    ),
];

/// The CLI leaves of each operation, keyed by its tool name.
fn cli_paths() -> BTreeMap<&'static str, Vec<String>> {
    struct Paths(BTreeMap<&'static str, Vec<String>>);
    impl Visitor for Paths {
        fn operation<O: Operation>(&mut self) {
            let face = O::SPEC.cli;
            let mut paths: Vec<String> = face
                .iter()
                .flat_map(|face| face.paths.iter().map(|path| path.join(" ")))
                .collect();
            paths.extend(
                face.and_then(|face| face.shortcut)
                    .map(|shortcut| shortcut.name.to_owned()),
            );
            self.0.insert(O::SPEC.name, paths);
        }
    }
    let mut paths = Paths(BTreeMap::new());
    visit(&mut paths);
    paths.0
}

fn hint(value: &Value) -> &str {
    match value.as_bool() {
        Some(true) => "true",
        Some(false) => "false",
        None => "absent",
    }
}

/// One block per advertised tool: its name, CLI leaves, title, hints, input
/// properties (`*` marks a required one) and output schema size.
fn inventory(tools: &[Value]) -> String {
    let cli = cli_paths();
    let mut text = String::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap_or("<unnamed>");
        let annotations = &tool["annotations"];
        let required: Vec<&str> = tool["inputSchema"]["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let properties: Vec<String> = tool["inputSchema"]["properties"]
            .as_object()
            .into_iter()
            .flat_map(|properties| properties.keys())
            .map(|key| {
                if required.contains(&key.as_str()) {
                    format!("{key}*")
                } else {
                    key.clone()
                }
            })
            .collect();
        let output_bytes = tool
            .get("outputSchema")
            .map_or(0, |schema| schema.to_string().len());
        let paths = cli
            .get(name)
            .map_or_else(String::new, |paths| paths.join(", "));
        writeln!(text, "{name}").unwrap();
        writeln!(text, "  cli: {paths}").unwrap();
        writeln!(text, "  title: {}", tool["title"].as_str().unwrap_or("")).unwrap();
        writeln!(
            text,
            "  hints: read_only={} destructive={} idempotent={} open_world={}",
            hint(&annotations["readOnlyHint"]),
            hint(&annotations["destructiveHint"]),
            hint(&annotations["idempotentHint"]),
            hint(&annotations["openWorldHint"]),
        )
        .unwrap();
        let properties = if properties.is_empty() {
            "none".to_owned()
        } else {
            properties.join(", ")
        };
        writeln!(text, "  properties: {properties}").unwrap();
        writeln!(text, "  output schema: {output_bytes} bytes").unwrap();
    }
    writeln!(text, "{} tools", tools.len()).unwrap();
    text
}

#[tokio::test]
async fn the_inventory_of_every_mode_is_pinned() {
    for (mode, settings) in MODES {
        let mut connection =
            McpConnection::open(crate::test_support::tools_with(&InMemory::new(), settings));
        let response = connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let listed = result_of(&response);
        let tools = listed["tools"].as_array().cloned().unwrap_or_default();
        insta::assert_snapshot!(format!("inventory_{mode}"), inventory(&tools));
    }
}

/// A harness answering tool calls without asking for confirmation, with a
/// result budget of `max_response_bytes`.
fn harness(max_response_bytes: usize) -> ToolHarness {
    ToolHarness::with(Settings {
        confirm_destructive: ConfirmDestructive::Off,
        max_response_bytes,
        ..SETTINGS
    })
}

#[tokio::test]
async fn a_paged_list_envelope_is_pinned() {
    let harness = harness(SETTINGS.max_response_bytes);
    harness.respond(
        Method::GET,
        "/api/series",
        Canned::ok(fixtures::SERIES_PAGE),
    );
    let result = harness
        .call(
            "bazarr_list_library",
            json!({ "media_type": "series", "page_size": 2 }),
        )
        .await;
    insta::assert_json_snapshot!("envelope_paged_list", result.raw());
}

#[tokio::test]
async fn a_single_record_envelope_is_pinned() {
    let harness = harness(SETTINGS.max_response_bytes);
    harness.respond(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let result = harness.call("bazarr_get_system_status", json!({})).await;
    insta::assert_json_snapshot!("envelope_single_record", result.raw());
}

#[tokio::test]
async fn a_queued_write_receipt_envelope_is_pinned() {
    let harness = harness(SETTINGS.max_response_bytes);
    harness.respond_no_content(Method::POST, "/api/system/backups");
    let result = harness.call("bazarr_create_system_backup", json!({})).await;
    insta::assert_json_snapshot!("envelope_queued_receipt", result.raw());
}

#[tokio::test]
async fn a_not_found_tool_error_envelope_is_pinned() {
    let harness = harness(SETTINGS.max_response_bytes);
    harness.respond(
        Method::DELETE,
        "/api/system/backups",
        Canned::status(reqwest::StatusCode::NOT_FOUND, "Not Found"),
    );
    let result = harness
        .call(
            "bazarr_delete_system_backup",
            json!({ "filename": "bazarr_backup_v1.zip" }),
        )
        .await;
    insta::assert_json_snapshot!("envelope_not_found", result.raw());
}

#[tokio::test]
async fn an_oversized_result_envelope_is_pinned() {
    let harness = harness(256);
    harness.respond(
        Method::GET,
        "/api/system/status",
        Canned::ok(fixtures::SYSTEM_STATUS),
    );
    let result = harness.call("bazarr_get_system_status", json!({})).await;
    assert!(result.is_error());
    insta::assert_json_snapshot!("envelope_oversized", result.raw());
}
