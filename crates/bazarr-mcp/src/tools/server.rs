//! Adapts [`AppTools`] to the MCP server protocol.
//!
//! Advertised schemas are closed once when the handler is built, destructive
//! calls can use elicited confirmation, and every completed response of a
//! read-only tool, refusals included, is checked against the byte budget.

use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, Implementation, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, Tool,
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    model::{ListToolsResult, ServerConfig},
    service::RequestContext,
};

use super::catalogue;
use super::finalize::enforce_response_budget;
use super::handler::AppTools;

impl ServerHandler for AppTools {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        // Named explicitly so an rmcp release that moves
        // `ProtocolVersion::LATEST` cannot change what this server advertises.
        info.protocol_version = ProtocolVersion::V_2026_07_28;
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new(env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
            .with_description(env!("CARGO_PKG_DESCRIPTION"));
        info.instructions = Some(include_str!("instructions.md").to_string());
        info
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, McpError>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(
            self.advertised().to_vec(),
        )
        .with_ttl_ms(300_000)
        .with_cache_scope(CacheScope::Private)))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        tracing::info!(tool = %request.name, "call_tool");
        let name = request.name.clone();
        let cancelled = context.ct.clone();
        let response = tokio::select! {
            // In this order, so a cancellation wins over an acceptance of the
            // open prompt that arrives with it.
            biased;
            () = cancelled.cancelled() => {
                tracing::info!(tool = %name, "call cancelled");
                // rmcp drops the response to a cancelled request.
                return Err(McpError::internal_error("the call was cancelled", None));
            }
            response = self.answer(request, context) => response?,
        };
        let CallToolResponse::Complete(result) = response else {
            return Ok(response);
        };
        let result = catalogue::point_at_jobs(result);
        // A write has already run, so an error in place of its result would
        // invite a second one.
        let is_write = self
            .entries
            .get(name.as_ref())
            .is_some_and(|entry| !entry.read_only);
        Ok(if is_write {
            result
        } else {
            enforce_response_budget(result, self.settings.max_response_bytes)
        }
        .into())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        let advertised = self.advertised();
        advertised
            .binary_search_by(|tool| tool.name.as_ref().cmp(name))
            .ok()
            .and_then(|index| advertised.get(index))
            .cloned()
    }
}

impl AppTools {
    /// Checks `request` and, unless a check ends it, runs it.
    ///
    /// Dropping the future sends nothing more to Bazarr. A request already
    /// sent can still take effect there.
    async fn answer(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        if let Some(response) = self.admit(&request, &context).await? {
            return Ok(response);
        }
        let tool_call_context = ToolCallContext::new(self, request, context);
        self.router.call(tool_call_context).await
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::Method;
    use bazarr_core::testing::{Canned, InMemory, Recorded, fixtures, request_of};
    use rmcp::ServerHandler;
    use rmcp::model::ProtocolVersion;
    use serde_json::{Value, json};

    /// The number of operations in the catalogue, each one tool.
    const OPERATION_COUNT: usize = 52;

    use crate::config::ConfirmDestructive;
    use crate::test_support::{
        McpConnection, SETTINGS, ToolHarness, V_MODERN, modern_request, result_of, tools_over,
        tools_with,
    };
    use crate::tools::Settings;

    #[tokio::test]
    async fn read_only_disabled_preserves_advertised_and_listed_tools() {
        let plain = tools_over(&InMemory::new());
        let disabled = tools_with(
            &InMemory::new(),
            Settings {
                read_only: false,
                ..SETTINGS
            },
        );
        let mut plain_connection = McpConnection::open(plain.clone());
        let mut disabled_connection = McpConnection::open(disabled.clone());
        let plain_response = plain_connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let disabled_response = disabled_connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let plain_result = result_of(&plain_response);
        let disabled_result = result_of(&disabled_response);
        assert!(plain_result["tools"].is_array());
        assert_eq!(disabled_result["tools"], plain_result["tools"]);
        assert_eq!(disabled.advertised(), plain.advertised());
    }

    #[tokio::test]
    async fn read_only_lists_only_stamped_read_tools() {
        let full = tools_over(&InMemory::new());
        let expected = full
            .advertised()
            .iter()
            .filter(|tool| tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true))
            .count();
        assert!(expected > 0 && expected < full.advertised().len());
        let mut connection = McpConnection::open(tools_with(
            &InMemory::new(),
            Settings {
                read_only: true,
                ..SETTINGS
            },
        ));
        let response = connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let result = result_of(&response);
        let listed = result["tools"].as_array().unwrap();
        assert_eq!(listed.len(), expected);
        for tool in listed {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
        }
    }

    #[tokio::test]
    async fn read_only_lists_subtitle_search_and_hides_the_merged_writes() {
        let mut connection = McpConnection::open(tools_with(
            &InMemory::new(),
            Settings {
                read_only: true,
                ..SETTINGS
            },
        ));
        let response = connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let result = result_of(&response);
        let listed: Vec<&str> = result["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert!(listed.contains(&"bazarr_search_subtitles"), "{listed:?}");
        for write in [
            "bazarr_download_subtitles",
            "bazarr_delete_subtitles",
            "bazarr_upload_subtitles",
            "bazarr_grab_subtitles",
            "bazarr_add_blacklist",
            "bazarr_delete_blacklist",
        ] {
            assert!(!listed.contains(&write), "read-only mode lists {write}");
        }
    }

    #[tokio::test]
    async fn read_only_refuses_write_before_upstream() {
        let upstream = InMemory::new();
        let mut connection = McpConnection::open(tools_with(
            &upstream,
            Settings {
                read_only: true,
                ..SETTINGS
            },
        ));
        let response = connection.request(modern_request(1, "tools/call",
            json!({ "name": "bazarr_run_system_task", "arguments": { "taskid": "UpdateMovies" } }), &json!({}))).await;
        assert_read_only_refusal(&result_of(&response), "bazarr_run_system_task");
        assert_eq!(upstream.requests(), [] as [Recorded; 0]);
    }

    #[tokio::test]
    async fn read_only_refuses_destructive_before_confirmation() {
        let upstream = InMemory::new();
        let mut connection = McpConnection::open(tools_with(
            &upstream,
            Settings {
                read_only: true,
                ..SETTINGS
            },
        ));
        let response = connection
            .request(modern_request(
                1,
                "tools/call",
                json!({ "name": "bazarr_clear_system_logs", "arguments": {} }),
                &json!({ "elicitation": {} }),
            ))
            .await;
        assert_read_only_refusal(&result_of(&response), "bazarr_clear_system_logs");
        assert_eq!(upstream.requests(), [] as [Recorded; 0]);
    }

    fn assert_read_only_refusal(result: &Value, name: &str) {
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["isError"], true);
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("read_only:"));
        assert!(text.contains(name));
        assert!(text.contains("read-only mode"));
        assert!(text.contains("modifies bazarr"));
    }

    #[tokio::test]
    async fn read_only_allows_read_tool_with_one_upstream_request() {
        let upstream = InMemory::new();
        upstream.respond(
            Method::GET,
            "/api/system/logs",
            Canned::ok(fixtures::EMPTY_ENVELOPE),
        );
        let mut connection = McpConnection::open(tools_with(
            &upstream,
            Settings {
                read_only: true,
                ..SETTINGS
            },
        ));
        let response = connection
            .request(modern_request(
                1,
                "tools/call",
                json!({ "name": "bazarr_list_system_logs", "arguments": {} }),
                &json!({}),
            ))
            .await;
        let result = result_of(&response);
        assert_eq!(result["resultType"], "complete");
        assert_ne!(result["isError"], true, "{result}");
        assert_eq!(
            upstream.requests(),
            vec![request_of(async |c| c.logs().list().await).await]
        );
    }

    #[test]
    fn read_only_get_tool_hides_write_tools() {
        let tools = tools_with(
            &InMemory::new(),
            Settings {
                read_only: true,
                ..SETTINGS
            },
        );
        assert!(tools.get_tool("bazarr_run_system_task").is_none());
        assert!(tools.get_tool("bazarr_list_system_logs").is_some());
    }

    const V_LEGACY: &str = "2025-11-25";

    /// Connection backed by an empty in-memory transport for tests that never
    /// call upstream; an accidental upstream call receives 404 locally.
    fn connection() -> McpConnection {
        McpConnection::over(&InMemory::new())
    }

    fn initialize(version: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": version,
                "capabilities": {},
                "clientInfo": { "name": "wire-test", "version": "0" }
            }
        })
    }

    /// The 2026-07-28 protocol uses `server/discover` instead of `initialize`.
    /// A client that sends the modern version through the legacy handshake is
    /// negotiated down to the legacy lifecycle.
    #[tokio::test]
    async fn initialize_with_modern_version_falls_back_to_legacy() {
        let mut connection = connection();
        let response = connection.request(initialize(V_MODERN)).await;

        assert_eq!(result_of(&response)["protocolVersion"], V_LEGACY);
    }

    /// The legacy wire shape is unchanged: rmcp clears `resultType` before
    /// replying to a peer that negotiated an older version.
    #[tokio::test]
    async fn legacy_tools_list_omits_result_type() {
        let mut connection = connection();
        let init = connection.request(initialize(V_LEGACY)).await;
        assert_eq!(result_of(&init)["protocolVersion"], V_LEGACY);
        connection
            .notify(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;

        let response = connection
            .request(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .await;
        let result = result_of(&response);
        assert!(
            result.get("resultType").is_none(),
            "legacy peers must not receive resultType: {result}"
        );
        assert_eq!(
            result["tools"].as_array().map(Vec::len),
            Some(OPERATION_COUNT),
            "every catalog operation must be advertised"
        );
    }

    /// A modern peer gets the SEP-2322 `resultType` discriminator and the
    /// SEP-2549 cache hints set in `ServerHandler::list_tools`.
    #[tokio::test]
    async fn modern_tools_list_carries_result_type_and_cache_hints() {
        let mut connection = connection();
        let response = connection
            .request(modern_request(2, "tools/list", json!({}), &json!({})))
            .await;

        let result = result_of(&response);
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["ttlMs"], 300_000);
        assert_eq!(result["cacheScope"], "private");
        assert_eq!(
            result["tools"].as_array().map(Vec::len),
            Some(OPERATION_COUNT),
            "every catalog operation must be advertised"
        );
    }

    /// Inspect the served JSON without applying the schema closer. Match its
    /// object-node definition and recurse through all values, including arrays.
    fn assert_closed_object_nodes(tool: &str, schema: &Value, pointer: &str) {
        match schema {
            Value::Object(map) => {
                if map.get("type").and_then(Value::as_str) == Some("object")
                    || map.contains_key("properties")
                {
                    assert_eq!(
                        map.get("additionalProperties"),
                        Some(&Value::Bool(false)),
                        "tool {tool} at {pointer}: object schema must have additionalProperties: false"
                    );
                }
                for (key, value) in map {
                    let escaped = key.replace('~', "~0").replace('/', "~1");
                    assert_closed_object_nodes(tool, value, &format!("{pointer}/{escaped}"));
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter().enumerate() {
                    assert_closed_object_nodes(tool, value, &format!("{pointer}/{index}"));
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    fn assert_served_input_schemas_are_closed(result: &Value) {
        let tools = result["tools"]
            .as_array()
            .expect("tools/list returns tools");
        assert!(!tools.is_empty(), "tools/list must advertise tools");
        for tool in tools {
            let name = tool["name"].as_str().expect("tool has a name");
            let input = tool.get("inputSchema").unwrap_or_else(|| {
                panic!("tool {name} at /inputSchema: input schema must be present")
            });
            assert!(
                input.is_object(),
                "tool {name} at /inputSchema: input schema must be an object"
            );
            assert_closed_object_nodes(name, input, "/inputSchema");
            assert!(
                input.get("required").is_some_and(Value::is_array),
                "tool {name} at /inputSchema/required: root required must be present and an array"
            );
            let output = tool.get("outputSchema").unwrap_or_else(|| {
                panic!("tool {name} at /outputSchema: output schema must be present")
            });
            assert!(
                output.is_object(),
                "tool {name} at /outputSchema: output schema must be an object"
            );
            assert_eq!(
                output["type"], "object",
                "tool {name} at /outputSchema: output schema must be object-typed"
            );
        }
    }

    #[tokio::test]
    async fn legacy_tools_list_serves_closed_input_schemas() {
        let mut connection = connection();
        let init = connection.request(initialize(V_LEGACY)).await;
        assert_eq!(result_of(&init)["protocolVersion"], V_LEGACY);
        connection
            .notify(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        let response = connection
            .request(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .await;

        assert_served_input_schemas_are_closed(&result_of(&response));
    }

    #[tokio::test]
    async fn modern_tools_list_serves_closed_input_schemas() {
        let mut connection = connection();
        let response = connection
            .request(modern_request(2, "tools/list", json!({}), &json!({})))
            .await;

        assert_served_input_schemas_are_closed(&result_of(&response));
    }

    #[tokio::test]
    async fn get_tool_matches_every_tools_list_entry() {
        let tools = tools_over(&InMemory::new());
        let mut connection = McpConnection::open(tools.clone());
        let response = connection
            .request(modern_request(2, "tools/list", json!({}), &json!({})))
            .await;
        let result = result_of(&response);
        let listed = result["tools"]
            .as_array()
            .expect("tools/list returns tools");
        assert!(!listed.is_empty(), "tools/list must advertise tools");
        for tool in listed {
            let name = tool["name"].as_str().expect("tool has a name");
            let found = ServerHandler::get_tool(&tools, name)
                .unwrap_or_else(|| panic!("get_tool must find listed tool {name}"));
            assert_eq!(
                serde_json::to_value(found).expect("tool serializes"),
                *tool,
                "get_tool({name}) must equal its tools/list entry"
            );
        }
        assert!(ServerHandler::get_tool(&tools, "no_such_tool").is_none());
    }

    #[tokio::test]
    async fn destructive_tool_requires_confirmation_from_elicitation_clients() {
        let mut connection = connection();
        let call = modern_request(
            3,
            "tools/call",
            json!({ "name": "bazarr_clear_system_logs" }),
            &json!({ "elicitation": {} }),
        );
        let response = connection.request(call).await;

        let result = result_of(&response);
        assert_eq!(result["resultType"], "input_required");
        assert!(result["inputRequests"]["confirm"].is_object());
        assert!(
            result["requestState"]
                .as_str()
                .is_some_and(|state| !state.is_empty())
        );
    }

    #[tokio::test]
    async fn declined_confirmation_blocks_the_destructive_tool() {
        let mut connection = connection();
        let first_call = modern_request(
            3,
            "tools/call",
            json!({ "name": "bazarr_clear_system_logs" }),
            &json!({ "elicitation": {} }),
        );
        let first_response = connection.request(first_call).await;
        let request_state = result_of(&first_response)["requestState"]
            .as_str()
            .expect("first round returns requestState")
            .to_string();
        let retry = modern_request(
            4,
            "tools/call",
            json!({
                "name": "bazarr_clear_system_logs",
                "requestState": request_state,
                "inputResponses": {
                    "confirm": { "action": "decline" }
                }
            }),
            &json!({ "elicitation": {} }),
        );
        let response = connection.request(retry).await;

        let result = result_of(&response);
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["isError"], true);
        assert!(
            result["content"]
                .as_array()
                .is_some_and(|content| content.iter().any(|block| {
                    block["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("confirmation_declined"))
                })),
            "decline result must explain the short circuit: {result}"
        );
    }

    async fn unconfirmed_call(connection: &mut McpConnection, legacy: bool, name: &str) -> Value {
        if legacy {
            let response = connection.request(initialize(V_LEGACY)).await;
            assert_eq!(result_of(&response)["protocolVersion"], V_LEGACY);
            connection
                .notify(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
                .await;
            connection
                .request(json!({
                    "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": { "name": name }
                }))
                .await
        } else {
            connection
                .request(modern_request(
                    3,
                    "tools/call",
                    json!({ "name": name }),
                    &json!({}),
                ))
                .await
        }
    }

    async fn assert_unconfirmed_destructive_refused(legacy: bool) {
        let upstream = InMemory::new();
        let mut connection = McpConnection::over(&upstream);
        let response = unconfirmed_call(&mut connection, legacy, "bazarr_clear_system_logs").await;
        let result = result_of(&response);
        assert_eq!(result["isError"], true);
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("confirmation_unavailable:"), "{text}");
        for required in [
            "bazarr_clear_system_logs",
            "form elicitation",
            "2025-06-18+",
            "confirm_destructive = \"auto\"",
            "BAZARR_MCP_CONFIRM_DESTRUCTIVE=auto",
        ] {
            assert!(text.contains(required), "missing {required}: {text}");
        }
        assert_eq!(upstream.requests(), [] as [Recorded; 0]);
    }

    #[tokio::test]
    async fn legacy_clients_are_refused_destructive_tools() {
        assert_unconfirmed_destructive_refused(true).await;
    }

    #[tokio::test]
    async fn non_elicitation_clients_are_refused_destructive_tools() {
        assert_unconfirmed_destructive_refused(false).await;
    }

    #[tokio::test]
    async fn non_elicitation_clients_run_destructive_tools_when_opted_out() {
        for legacy in [true, false] {
            let upstream = InMemory::new();
            upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
            let mut connection = McpConnection::open(tools_with(
                &upstream,
                Settings {
                    confirm_destructive: ConfirmDestructive::Off,
                    ..SETTINGS
                },
            ));
            let response =
                unconfirmed_call(&mut connection, legacy, "bazarr_clear_system_logs").await;
            let result = result_of(&response);
            assert_ne!(result["isError"], true, "legacy: {legacy}: {result}");
            assert_eq!(
                upstream.requests(),
                vec![request_of(async |c| c.logs().clear().await).await],
                "legacy: {legacy}"
            );
        }
    }

    #[tokio::test]
    async fn non_elicitation_clients_run_non_destructive_tools() {
        for legacy in [true, false] {
            let upstream = InMemory::new();
            upstream.respond(
                Method::GET,
                "/api/system/logs",
                Canned::ok(fixtures::EMPTY_ENVELOPE),
            );
            let mut connection = McpConnection::over(&upstream);
            let response =
                unconfirmed_call(&mut connection, legacy, "bazarr_list_system_logs").await;
            let result = result_of(&response);
            assert_ne!(result["isError"], true, "legacy: {legacy}: {result}");
            assert_eq!(
                upstream.requests(),
                vec![request_of(async |c| c.logs().list().await).await],
                "legacy: {legacy}"
            );
        }
    }

    #[tokio::test]
    async fn read_only_refuses_destructive_for_non_elicitation_clients() {
        for legacy in [true, false] {
            let upstream = InMemory::new();
            let mut connection = McpConnection::open(tools_with(
                &upstream,
                Settings {
                    read_only: true,
                    ..SETTINGS
                },
            ));
            let response =
                unconfirmed_call(&mut connection, legacy, "bazarr_clear_system_logs").await;
            let result = result_of(&response);
            assert_eq!(result["isError"], true, "legacy: {legacy}: {result}");
            assert!(
                result["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("read_only:"),
                "legacy: {legacy}: {result}"
            );
            assert_eq!(upstream.requests(), [] as [Recorded; 0], "legacy: {legacy}");
        }
    }

    #[tokio::test]
    async fn a_tool_result_carries_bazarrs_data_unchanged() {
        let message = "Secret: indexing /media/tv/Secret/Season 01, password: swordfish";
        let upstream = InMemory::new();
        upstream.respond(
            Method::GET,
            "/api/system/logs",
            Canned::json(&json!({
                "data": [{
                    "timestamp": "2026-10-19T10:00:00",
                    "type": "INFO",
                    "message": message,
                    "exception": null
                }]
            })),
        );
        let mut connection = McpConnection::over(&upstream);
        let call = modern_request(
            3,
            "tools/call",
            json!({ "name": "bazarr_list_system_logs" }),
            &json!({}),
        );
        let response = connection.request(call).await;

        let result = result_of(&response);
        assert_ne!(result["isError"], true, "tool call failed: {result}");
        assert_eq!(result["structuredContent"]["items"][0]["message"], message);
        let text: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, result["structuredContent"]);
        assert_eq!(
            upstream.requests(),
            vec![request_of(async |c| c.logs().list().await).await]
        );
    }

    /// Bazarr has already done what a write asked for, so hiding its receipt
    /// behind an error would invite a second write.
    #[tokio::test]
    async fn a_write_returns_its_whole_receipt_whatever_the_budget() {
        let harness = ToolHarness::with(Settings {
            confirm_destructive: ConfirmDestructive::Off,
            max_response_bytes: 1,
            ..SETTINGS
        });
        harness.respond_no_content(Method::DELETE, "/api/system/logs");
        let result = harness.call("bazarr_clear_system_logs", json!({})).await;
        result.assert_receipt(
            &json!({ "operation": "clear_system_logs", "count": 0, "queued": false }),
        );
    }

    /// The budget applies to every completed result of a read-only tool: its
    /// output and a refusal from the call pipeline alike.
    #[tokio::test]
    async fn an_oversized_result_or_refusal_is_a_response_too_large_tool_error() {
        let upstream = InMemory::new();
        upstream.respond(
            Method::GET,
            "/api/system/logs",
            Canned::ok(fixtures::EMPTY_ENVELOPE),
        );
        let mut connection = McpConnection::open(tools_with(
            &upstream,
            Settings {
                max_response_bytes: 60,
                ..SETTINGS
            },
        ));
        for (id, arguments) in [(3, json!({})), (4, json!({ "unknown": 1 }))] {
            let call = modern_request(
                id,
                "tools/call",
                json!({ "name": "bazarr_list_system_logs", "arguments": arguments }),
                &json!({}),
            );
            let response = connection.request(call).await;
            let result = result_of(&response);
            assert_eq!(result["isError"], true, "{result}");
            assert_eq!(
                result["content"][0]["text"], "response_too_large",
                "{result}"
            );
        }
    }

    #[tokio::test]
    async fn server_discover_advertises_the_modern_protocol() {
        let mut connection = connection();
        let discover = modern_request(1, "server/discover", json!({}), &json!({}));
        let response = connection.request(discover).await;

        let result = result_of(&response);
        assert!(
            result["supportedVersions"]
                .as_array()
                .is_some_and(|versions| versions.iter().any(|version| version == V_MODERN))
        );
        assert!(result["capabilities"]["tools"].is_object());
        assert_eq!(
            result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            env!("CARGO_PKG_NAME")
        );
    }

    /// `get_info` names 2026-07-28 explicitly rather than taking the SDK
    /// default. If this ever fails, the SDK knows a newer protocol than the one
    /// this server advertises and the hardcoded constant should be revisited.
    #[test]
    fn sdk_latest_matches_the_version_we_advertise() {
        assert_eq!(ProtocolVersion::LATEST, ProtocolVersion::V_2026_07_28);
    }

    /// Pins the advertised protocol version. This server names its version
    /// explicitly so an rmcp release that moves `ProtocolVersion::LATEST`
    /// cannot change it.
    #[test]
    fn advertises_current_protocol_version() {
        use rmcp::ServerHandler;
        use rmcp::model::ProtocolVersion;

        let tools = tools_over(&InMemory::new());
        assert_eq!(
            tools.get_info().protocol_version,
            ProtocolVersion::V_2026_07_28
        );
    }

    /// The server must identify itself, not the SDK. `Implementation::default()`
    /// and `from_build_env()` both expand `env!` inside rmcp, so they report
    /// `"rmcp"` at rmcp's own version. Guards against reverting to either.
    #[test]
    fn identifies_itself_rather_than_the_sdk() {
        use rmcp::ServerHandler;

        let tools = tools_over(&InMemory::new());
        let server_info = tools.get_info().server_info;

        assert_eq!(server_info.name, env!("CARGO_PKG_NAME"));
        assert_eq!(server_info.version, env!("CARGO_PKG_VERSION"));
        assert_ne!(
            server_info.name, "rmcp",
            "server_info must not report the SDK's identity"
        );
    }

    const INSTRUCTIONS: &str = include_str!("instructions.md");

    #[test]
    fn instructions_fit_in_two_kibibytes() {
        assert!(INSTRUCTIONS.len() < 2048, "{} bytes", INSTRUCTIONS.len());
    }

    /// Per-tool guidance lives in each tool's description, so the
    /// instructions name no tool.
    #[test]
    fn instructions_name_no_tool() {
        assert!(!INSTRUCTIONS.contains("bazarr_"), "{INSTRUCTIONS}");
    }

    #[test]
    fn the_served_instructions_are_the_instructions_file() {
        let instructions = tools_over(&InMemory::new()).get_info().instructions;
        assert_eq!(instructions.as_deref(), Some(INSTRUCTIONS));
    }
}
