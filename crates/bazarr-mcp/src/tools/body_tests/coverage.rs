//! The router-wide body-test checks: every registered tool has a body test
//! and rejects unknown fields.

use std::collections::BTreeSet;

use bazarr_core::testing::InMemory;
use serde_json::json;

use crate::test_support::{ToolHarness, tools_over};

/// `(tool name, test fn)` pairs: the test calls that tool through the harness.
pub(super) type Coverage = &'static [(&'static str, fn())];

/// Every group's coverage table.
const COVERAGE: &[Coverage] = &[
    super::actions::COVERAGE,
    super::blacklist::COVERAGE,
    super::history::COVERAGE,
    super::languages::COVERAGE,
    super::library::COVERAGE,
    super::providers::COVERAGE,
    super::subtitle_edit::COVERAGE,
    super::subtitle_info::COVERAGE,
    super::subtitles::COVERAGE,
    super::system::COVERAGE,
    super::uploads::COVERAGE,
];

#[test]
fn every_registered_tool_has_a_body_test() {
    let registered: BTreeSet<String> = tools_over(&InMemory::new())
        .router
        .list_all()
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    let covered: BTreeSet<&str> = COVERAGE
        .iter()
        .flat_map(|table| table.iter())
        .map(|(tool, _test)| *tool)
        .collect();

    let missing: Vec<&String> = registered
        .iter()
        .filter(|tool| !covered.contains(tool.as_str()))
        .collect();
    let unregistered: Vec<&&str> = covered
        .iter()
        .filter(|tool| !registered.contains(**tool))
        .collect();
    assert!(
        missing.is_empty(),
        "registered tools with no body test: {missing:?}"
    );
    assert!(
        unregistered.is_empty(),
        "body tests listed for tools the router does not register: {unregistered:?}"
    );
}

#[tokio::test]
async fn every_tool_rejects_unknown_fields_before_any_request() {
    let harness = ToolHarness::start();
    let tools = tools_over(&InMemory::new()).router.list_all();
    let mut checked = 0;

    for tool in tools {
        let result = harness.call(&tool.name, json!({ "unexpected": 1 })).await;
        assert!(
            result.is_error(),
            "{} accepted an unknown field: {result:?}",
            tool.name
        );
        let error = result.error_text();
        assert!(
            error.contains("unknown field `unexpected`"),
            "{} did not name the unknown field: {error}",
            tool.name
        );
        harness.expect_no_requests();
        checked += 1;
    }

    assert!(checked > 0, "no tools were checked");
}
