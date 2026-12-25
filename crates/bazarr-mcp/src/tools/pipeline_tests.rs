//! Wire tests of the call pipeline: the read-only gate, undeclared keys,
//! decoding and confirmation run in that order, each before anything that
//! reaches Bazarr or prompts the user.

use bazarr_core::Method;
use bazarr_core::testing::{Canned, InMemory, Recorded, request_of};
use serde_json::{Value, json};

use crate::config::ConfirmDestructive;
use crate::test_support::{McpConnection, SETTINGS, modern_request, result_of, tools_with};
use crate::tools::{AppTools, Settings};

/// Client capabilities of a client that can elicit a form, and of one that
/// cannot.
fn capabilities(can_elicit: bool) -> Value {
    if can_elicit {
        json!({ "elicitation": {} })
    } else {
        json!({})
    }
}

fn confirming(upstream: &InMemory, mode: ConfirmDestructive) -> AppTools {
    tools_with(
        upstream,
        Settings {
            confirm_destructive: mode,
            ..SETTINGS
        },
    )
}

async fn call(connection: &mut McpConnection, params: Value, can_elicit: bool) -> Value {
    result_of(
        &connection
            .request(modern_request(
                1,
                "tools/call",
                params,
                &capabilities(can_elicit),
            ))
            .await,
    )
}

fn text_of(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap_or_default()
}

fn no_requests() -> [Recorded; 0] {
    []
}

#[tokio::test]
async fn each_confirmation_mode_treats_each_client_as_configured() {
    for mode in [
        ConfirmDestructive::Auto,
        ConfirmDestructive::Require,
        ConfirmDestructive::Off,
    ] {
        for can_elicit in [true, false] {
            let upstream = InMemory::new();
            upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
            let mut connection = McpConnection::open(confirming(&upstream, mode));
            let result = call(
                &mut connection,
                json!({ "name": "bazarr_clear_system_logs" }),
                can_elicit,
            )
            .await;
            let case = format!("{mode:?}, can elicit: {can_elicit}: {result}");
            match (mode, can_elicit) {
                (ConfirmDestructive::Auto | ConfirmDestructive::Require, true) => {
                    assert_eq!(result["resultType"], "input_required", "{case}");
                    assert_eq!(upstream.requests(), no_requests(), "{case}");
                }
                (ConfirmDestructive::Require, false) => {
                    assert_eq!(result["isError"], true, "{case}");
                    assert!(
                        text_of(&result).starts_with("confirmation_unavailable:"),
                        "{case}"
                    );
                    assert_eq!(upstream.requests(), no_requests(), "{case}");
                }
                (ConfirmDestructive::Auto, false) | (ConfirmDestructive::Off, _) => {
                    assert_eq!(result["resultType"], "complete", "{case}");
                    assert_ne!(result["isError"], true, "{case}");
                    assert_eq!(
                        upstream.requests(),
                        vec![request_of(async |c| c.logs().clear().await).await],
                        "{case}"
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn an_undeclared_key_is_refused_before_confirmation() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let result = call(
        &mut connection,
        json!({ "name": "bazarr_clear_system_logs", "arguments": { "x": 1 } }),
        true,
    )
    .await;
    assert_eq!(result["resultType"], "complete", "{result}");
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(
        text_of(&result),
        "invalid_arguments: unknown field `x`; this tool takes no arguments"
    );
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn an_undeclared_key_names_every_unexpected_and_accepted_key() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let result = call(
        &mut connection,
        json!({
            "name": "bazarr_delete_system_job",
            "arguments": { "id": 5, "force": true, "all": true }
        }),
        true,
    )
    .await;
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(
        text_of(&result),
        "invalid_arguments: unknown fields `all`, `force`; accepted: `id`"
    );
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn a_wrongly_typed_argument_is_a_decode_error_before_confirmation() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let result = call(
        &mut connection,
        json!({ "name": "bazarr_delete_system_job", "arguments": { "id": "SENTINEL" } }),
        true,
    )
    .await;
    assert_eq!(result["resultType"], "complete", "{result}");
    assert_eq!(result["isError"], true, "{result}");
    let text = text_of(&result);
    assert!(text.starts_with("invalid_arguments: id: "), "{text}");
    assert!(!text.contains("SENTINEL"), "{text}");
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn a_missing_argument_is_a_decode_error_before_confirmation() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let result = call(
        &mut connection,
        json!({ "name": "bazarr_delete_system_job" }),
        true,
    )
    .await;
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(text_of(&result), "invalid_arguments: missing field `id`");
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn arguments_that_do_not_fit_together_are_refused_before_confirmation() {
    let refusals = [
        (
            "bazarr_delete_subtitles",
            json!({
                "media_type": "episode", "id": 10, "language": "en", "path": "/tv/ep.en.srt"
            }),
            "invalid series_id: an episode needs its series id",
        ),
        (
            "bazarr_add_blacklist",
            json!({
                "media_type": "movie", "id": 7, "series_id": 1, "provider": "opensubtitlescom",
                "subs_id": "abc", "language": "en", "subtitles_path": "/movies/film.en.srt"
            }),
            "invalid series_id: a movie takes no series id",
        ),
        (
            "bazarr_delete_blacklist",
            json!({ "media_type": "movie" }),
            "invalid selector: specify either all, or both a provider and a subtitle id",
        ),
        (
            "bazarr_clear_profile",
            json!({ "media_type": "series", "movie_ids": [7] }),
            "invalid movie_ids: media_type series takes no movie_ids",
        ),
        (
            "bazarr_sync_subtitles",
            json!({
                "media_type": "movie", "id": 7, "language": "en", "path": "/movies/film.en.srt",
                "quality_min_score": 1.5
            }),
            "invalid quality_min_score: must be between 0.0 and 1.0",
        ),
    ];
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    for (tool, arguments, reason) in refusals {
        let result = call(
            &mut connection,
            json!({ "name": tool, "arguments": arguments }),
            true,
        )
        .await;
        assert_eq!(result["isError"], true, "{tool}: {result}");
        assert_eq!(
            text_of(&result),
            format!("invalid_arguments: {reason}"),
            "{tool}"
        );
    }
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn the_prompt_names_the_operation_its_consequence_and_every_argument() {
    let upstream = InMemory::new();
    let tools = confirming(&upstream, ConfirmDestructive::Require);
    let params = json!({
        "name": "bazarr_delete_subtitles",
        "arguments": {
            "media_type": "episode", "id": 10, "series_id": 1, "language": "en",
            "path": "/tv/Show/S01E01.en.srt", "hi": true
        }
    });
    let expected = "Run bazarr_delete_subtitles (Delete subtitle)?\n\
                    Deletes the subtitle file from disk. This cannot be undone.\n\
                    \n\
                    media_type: \"episode\"\n\
                    id: 10\n\
                    series_id: 1\n\
                    language: \"en\"\n\
                    path: \"/tv/Show/S01E01.en.srt\"\n\
                    hi: true";

    let stateless = call(
        &mut McpConnection::open(tools.clone()),
        params.clone(),
        true,
    )
    .await;
    assert_eq!(
        stateless["inputRequests"]["confirm"]["params"]["message"], expected,
        "{stateless}"
    );

    let mut legacy = McpConnection::open(tools);
    init_legacy(&mut legacy, "2025-06-18", json!({ "elicitation": {} })).await;
    legacy
        .notify(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": params }))
        .await;
    let interactive = legacy.next_message().await;
    assert_eq!(interactive["params"]["message"], expected, "{interactive}");
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn the_prompt_shows_a_value_that_imitates_other_lines_on_one_line() {
    let mut connection =
        McpConnection::open(confirming(&InMemory::new(), ConfirmDestructive::Require));
    let result = call(
        &mut connection,
        json!({
            "name": "bazarr_delete_system_backup",
            "arguments": { "filename": "a.zip\"\nfilename: \u{202e}piz.b" }
        }),
        true,
    )
    .await;
    let message = result["inputRequests"]["confirm"]["params"]["message"]
        .as_str()
        .unwrap_or_default();
    assert!(
        message.ends_with("\n\nfilename: \"a.zip\\\"\\nfilename: \\u{202e}piz.b\""),
        "{message}"
    );
}

#[tokio::test]
async fn read_only_refuses_a_write_tool_before_key_checks_and_decoding() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(tools_with(
        &upstream,
        Settings {
            read_only: true,
            ..SETTINGS
        },
    ));
    for arguments in [json!({ "x": 1 }), json!({ "id": "SENTINEL" })] {
        let result = call(
            &mut connection,
            json!({ "name": "bazarr_delete_system_job", "arguments": arguments }),
            true,
        )
        .await;
        assert!(text_of(&result).starts_with("read_only:"), "{result}");
    }
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn read_only_refuses_an_unknown_tool() {
    let mut connection = McpConnection::open(tools_with(
        &InMemory::new(),
        Settings {
            read_only: true,
            ..SETTINGS
        },
    ));
    let result = call(&mut connection, json!({ "name": "no_such_tool" }), true).await;
    assert_eq!(result["isError"], true, "{result}");
    assert!(text_of(&result).starts_with("read_only:"), "{result}");
    assert!(text_of(&result).contains("no_such_tool"), "{result}");
}

/// Asks for a confirmation of `bazarr_clear_system_logs` and returns its
/// sealed state.
async fn sealed_state(connection: &mut McpConnection) -> String {
    let first = call(
        connection,
        json!({ "name": "bazarr_clear_system_logs" }),
        true,
    )
    .await;
    first["requestState"]
        .as_str()
        .unwrap_or_else(|| panic!("no requestState: {first}"))
        .to_owned()
}

async fn answer(connection: &mut McpConnection, sealed: &str, response: Value) -> Value {
    call(
        connection,
        json!({
            "name": "bazarr_clear_system_logs",
            "requestState": sealed,
            "inputResponses": { "confirm": response }
        }),
        true,
    )
    .await
}

fn accept() -> Value {
    json!({ "action": "accept", "content": { "confirm": true } })
}

#[tokio::test]
async fn a_replayed_confirmation_is_refused_without_a_second_request() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let tools = confirming(&upstream, ConfirmDestructive::Require);
    let mut connection = McpConnection::open(tools.clone());
    let sealed = sealed_state(&mut connection).await;

    let accepted = answer(&mut connection, &sealed, accept()).await;
    assert_ne!(accepted["isError"], true, "{accepted}");
    let clear = request_of(async |c| c.logs().clear().await).await;
    assert_eq!(upstream.requests(), vec![clear.clone()]);

    // A second connection to a clone of the handler shares the spent ids.
    let mut other = McpConnection::open(tools);
    for replaying in [&mut connection, &mut other] {
        let replayed = answer(replaying, &sealed, accept()).await;
        assert_eq!(replayed["isError"], true, "{replayed}");
        assert!(
            text_of(&replayed).starts_with("confirmation_replayed:"),
            "{replayed}"
        );
    }
    assert_eq!(upstream.requests(), vec![clear]);
}

#[tokio::test]
async fn absent_and_empty_arguments_are_the_same_confirmed_call() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let sealed = sealed_state(&mut connection).await;

    let result = call(
        &mut connection,
        json!({
            "name": "bazarr_clear_system_logs",
            "arguments": {},
            "requestState": sealed,
            "inputResponses": { "confirm": accept() }
        }),
        true,
    )
    .await;
    assert_ne!(result["isError"], true, "{result}");
    assert_eq!(
        upstream.requests(),
        vec![request_of(async |c| c.logs().clear().await).await]
    );
}

#[tokio::test]
async fn a_declined_confirmation_can_be_answered_again() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    let sealed = sealed_state(&mut connection).await;

    let declined = answer(&mut connection, &sealed, json!({ "action": "decline" })).await;
    assert!(
        text_of(&declined).starts_with("confirmation_declined:"),
        "{declined}"
    );
    assert_eq!(upstream.requests(), no_requests());

    let accepted = answer(&mut connection, &sealed, accept()).await;
    assert_ne!(accepted["isError"], true, "{accepted}");
    assert_eq!(
        upstream.requests(),
        vec![request_of(async |c| c.logs().clear().await).await]
    );
}

/// Initializes a legacy stateful connection with `protocol_version` and
/// `client_capabilities`.
async fn init_legacy(
    connection: &mut McpConnection,
    protocol_version: &str,
    client_capabilities: Value,
) {
    let init = connection
        .request(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": protocol_version,
                "capabilities": client_capabilities,
                "clientInfo": { "name": "legacy-wire-test", "version": "0" }
            }
        }))
        .await;
    assert_eq!(result_of(&init)["protocolVersion"], protocol_version);
    connection
        .notify(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await;
}

/// Sends a legacy `tools/call` for `bazarr_clear_system_logs`, expects a
/// server-to-client `elicitation/create` request, replies with `reply`, and
/// returns the `tools/call` result.
async fn legacy_elicited_call(
    connection: &mut McpConnection,
    reply: impl FnOnce(Value) -> Value,
) -> (Value, Value) {
    connection
        .notify(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "bazarr_clear_system_logs" }
        }))
        .await;
    let elicit_req = connection.next_message().await;
    assert_eq!(elicit_req["method"], "elicitation/create", "{elicit_req}");
    let response_msg = reply(elicit_req["id"].clone());
    connection.notify(response_msg).await;
    let tool_response = connection.next_message().await;
    assert_eq!(tool_response["id"], 2, "{tool_response}");
    (elicit_req, result_of(&tool_response))
}

#[tokio::test]
async fn legacy_2025_06_18_and_2025_11_25_interactive_confirmation_accepts_and_runs() {
    for (version, caps, mode) in [
        (
            "2025-06-18",
            json!({ "elicitation": {} }),
            ConfirmDestructive::Require,
        ),
        (
            "2025-06-18",
            json!({ "elicitation": {} }),
            ConfirmDestructive::Auto,
        ),
        (
            "2025-11-25",
            json!({ "elicitation": { "form": {} } }),
            ConfirmDestructive::Require,
        ),
        (
            "2025-11-25",
            json!({ "elicitation": { "form": {} } }),
            ConfirmDestructive::Auto,
        ),
    ] {
        let upstream = InMemory::new();
        upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
        let mut connection = McpConnection::open(confirming(&upstream, mode));
        init_legacy(&mut connection, version, caps).await;

        let (elicit_req, result) = legacy_elicited_call(&mut connection, |id| {
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "action": "accept", "content": { "confirm": true } }
            })
        })
        .await;

        assert!(
            elicit_req["params"]["message"]
                .as_str()
                .is_some_and(|msg| msg.contains("bazarr_clear_system_logs")),
            "{elicit_req}"
        );
        assert_eq!(
            elicit_req["params"]["requestedSchema"]["properties"]["confirm"]["type"], "boolean",
            "{elicit_req}"
        );
        assert_ne!(result["isError"], true, "{version} {mode:?}: {result}");
        assert_eq!(
            upstream.requests(),
            vec![request_of(async |c| c.logs().clear().await).await]
        );
    }
}

#[tokio::test]
async fn legacy_2025_06_18_decline_cancel_false_and_error_block_the_destructive_tool() {
    let cases = [
        (
            "decline",
            json!({ "result": { "action": "decline" } }),
            "action 'decline'",
        ),
        (
            "cancel",
            json!({ "result": { "action": "cancel" } }),
            "action 'cancel'",
        ),
        (
            "accept_false",
            json!({ "result": { "action": "accept", "content": { "confirm": false } } }),
            "confirm=true",
        ),
        (
            "accept_missing_content",
            json!({ "result": { "action": "accept" } }),
            "confirm=true",
        ),
        (
            "client_error",
            json!({ "error": { "code": -32603, "message": "elicitation error" } }),
            "elicitation request failed",
        ),
    ];
    for (label, mut payload, expected_fragment) in cases {
        let upstream = InMemory::new();
        upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
        let mut connection =
            McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
        init_legacy(&mut connection, "2025-06-18", json!({ "elicitation": {} })).await;

        let (_elicit_req, result) = legacy_elicited_call(&mut connection, |id| {
            payload["jsonrpc"] = json!("2.0");
            payload["id"] = id;
            payload
        })
        .await;

        assert_eq!(result["isError"], true, "{label}: {result}");
        let text = text_of(&result);
        assert!(
            text.starts_with("confirmation_declined:"),
            "{label}: {text}"
        );
        assert!(
            text.contains(expected_fragment),
            "{label}: expected {expected_fragment:?} in {text:?}"
        );
        assert_eq!(upstream.requests(), no_requests(), "{label}");
    }
}

#[tokio::test]
async fn a_cancelled_call_does_not_run_when_its_open_prompt_is_then_accepted() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    init_legacy(&mut connection, "2025-06-18", json!({ "elicitation": {} })).await;

    connection
        .notify(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "bazarr_clear_system_logs" }
        }))
        .await;
    let elicit_req = connection.next_message().await;
    assert_eq!(elicit_req["method"], "elicitation/create", "{elicit_req}");
    connection
        .notify(json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": { "requestId": 2 }
        }))
        .await;
    connection
        .notify(json!({ "jsonrpc": "2.0", "id": elicit_req["id"], "result": accept() }))
        .await;

    // The server reads in order, so it has handled the acceptance once it
    // answers this.
    let ping = connection
        .request(json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }))
        .await;
    assert!(ping["result"].is_object(), "{ping}");
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test(start_paused = true)]
async fn legacy_2025_06_18_elicitation_timeout_declines_without_upstream_request() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    init_legacy(&mut connection, "2025-06-18", json!({ "elicitation": {} })).await;

    connection
        .notify(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "bazarr_clear_system_logs" }
        }))
        .await;
    let elicit_req = connection.next_message().await;
    assert_eq!(elicit_req["method"], "elicitation/create", "{elicit_req}");

    // Do not reply to the elicitation; paused Tokio time advances past SEAL_TTL,
    // so rmcp cancels the timed-out elicitation before returning the tool error.
    let tool_response = loop {
        let message = connection.next_message().await;
        if message["id"] == 2 {
            break message;
        }
        assert_eq!(message["method"], "notifications/cancelled", "{message}");
    };
    let result = result_of(&tool_response);
    assert_eq!(result["isError"], true, "{result}");
    assert_eq!(
        text_of(&result),
        "confirmation_declined: confirmation timed out"
    );
    assert_eq!(upstream.requests(), no_requests());
}

#[tokio::test]
async fn legacy_2025_06_18_off_mode_skips_elicitation() {
    let upstream = InMemory::new();
    upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Off));
    init_legacy(&mut connection, "2025-06-18", json!({ "elicitation": {} })).await;

    let response = connection
        .request(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "bazarr_clear_system_logs" }
        }))
        .await;
    let result = result_of(&response);
    assert_ne!(result["isError"], true, "{result}");
    assert_eq!(
        upstream.requests(),
        vec![request_of(async |c| c.logs().clear().await).await]
    );
}

#[tokio::test]
async fn legacy_clients_without_form_elicitation_or_before_2025_06_18_follow_auto_and_require() {
    let unsupported_clients = [
        ("2025-06-18", json!({})),
        ("2025-11-25", json!({ "elicitation": { "url": {} } })),
        ("2025-03-26", json!({ "elicitation": {} })),
    ];
    for (version, caps) in unsupported_clients {
        for mode in [ConfirmDestructive::Require, ConfirmDestructive::Auto] {
            let upstream = InMemory::new();
            upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
            let mut connection = McpConnection::open(confirming(&upstream, mode));
            init_legacy(&mut connection, version, caps.clone()).await;

            let response = connection
                .request(json!({
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "tools/call",
                    "params": { "name": "bazarr_clear_system_logs" }
                }))
                .await;
            let result = result_of(&response);
            let case = format!("{version} {caps} {mode:?}: {result}");
            match mode {
                ConfirmDestructive::Require => {
                    assert_eq!(result["isError"], true, "{case}");
                    assert!(
                        text_of(&result).starts_with("confirmation_unavailable:"),
                        "{case}"
                    );
                    assert_eq!(upstream.requests(), no_requests(), "{case}");
                }
                ConfirmDestructive::Auto => {
                    assert_ne!(result["isError"], true, "{case}");
                    assert_eq!(
                        upstream.requests(),
                        vec![request_of(async |c| c.logs().clear().await).await],
                        "{case}"
                    );
                }
                ConfirmDestructive::Off => {}
            }
        }
    }
}

#[tokio::test]
async fn legacy_2025_06_18_invalid_arguments_are_refused_before_elicitation() {
    let upstream = InMemory::new();
    let mut connection = McpConnection::open(confirming(&upstream, ConfirmDestructive::Require));
    init_legacy(&mut connection, "2025-06-18", json!({ "elicitation": {} })).await;

    let response = connection
        .request(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "bazarr_clear_system_logs",
                "arguments": { "unexpected": true }
            }
        }))
        .await;
    let result = result_of(&response);
    assert_eq!(result["isError"], true, "{result}");
    assert!(
        text_of(&result).starts_with("invalid_arguments:"),
        "{result}"
    );
    assert_eq!(upstream.requests(), no_requests());
}
