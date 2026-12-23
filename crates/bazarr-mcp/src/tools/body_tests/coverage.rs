//! The router-wide body-test checks: every registered tool has a body test,
//! rejects unknown fields, and no per-kind twin tool is listed.

use std::collections::BTreeSet;

use bazarr_core::testing::InMemory;
use serde_json::json;

use crate::test_support::{McpConnection, ToolHarness, modern_request, result_of, tools_over};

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

/// The tools each served by one `media_type`-keyed tool.
const MERGED: [&str; 11] = [
    "bazarr_scan_disk",
    "bazarr_search_missing",
    "bazarr_sync_metadata",
    "bazarr_search_wanted",
    "bazarr_set_profile",
    "bazarr_clear_profile",
    "bazarr_list_tags",
    "bazarr_list_library",
    "bazarr_list_blacklist",
    "bazarr_list_history",
    "bazarr_list_wanted",
];

/// The per-kind twins those tools replace, none of them kept as an alias.
const REPLACED: [&str; 36] = [
    "bazarr_scan_series_disk",
    "bazarr_scan_movie_disk",
    "bazarr_search_series_missing",
    "bazarr_search_movie_missing",
    "bazarr_sync_series",
    "bazarr_sync_movie",
    "bazarr_search_series_wanted",
    "bazarr_search_movies_wanted",
    "bazarr_set_series_profile",
    "bazarr_set_movie_profile",
    "bazarr_clear_series_profile",
    "bazarr_clear_movie_profile",
    "bazarr_list_series_tags",
    "bazarr_list_movie_tags",
    "bazarr_list_series",
    "bazarr_list_movies",
    "bazarr_list_episode_blacklist",
    "bazarr_list_movie_blacklist",
    "bazarr_list_episode_history",
    "bazarr_list_movie_history",
    "bazarr_list_episodes_wanted",
    "bazarr_list_movies_wanted",
    "bazarr_download_episode_subtitles",
    "bazarr_download_movie_subtitles",
    "bazarr_delete_episode_subtitles",
    "bazarr_delete_movie_subtitles",
    "bazarr_upload_episode_subtitles",
    "bazarr_upload_movie_subtitles",
    "bazarr_grab_episode_subtitles",
    "bazarr_grab_movie_subtitles",
    "bazarr_search_episode_subtitles",
    "bazarr_search_movie_subtitles",
    "bazarr_add_episode_blacklist",
    "bazarr_add_movie_blacklist",
    "bazarr_delete_episode_blacklist",
    "bazarr_delete_movie_blacklist",
];

/// `tools/list` serves 52 tools: each merged tool, and none of the per-kind
/// twins it replaces.
#[tokio::test]
async fn tools_list_serves_the_merged_tools_and_none_of_their_twins() {
    let mut connection = McpConnection::over(&InMemory::new());
    let response = connection
        .request(modern_request(1, "tools/list", json!({}), &json!({})))
        .await;
    let result = result_of(&response);
    let listed: BTreeSet<&str> = result["tools"]
        .as_array()
        .expect("tools/list returns a tool array")
        .iter()
        .map(|tool| tool["name"].as_str().expect("every tool has a name"))
        .collect();

    assert_eq!(listed.len(), 52, "{listed:?}");
    for merged in MERGED {
        assert!(listed.contains(merged), "tools/list does not list {merged}");
    }
    for removed in REPLACED {
        assert!(
            !listed.contains(removed),
            "tools/list still lists {removed}"
        );
    }
}
