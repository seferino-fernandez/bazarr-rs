//! Shared test harness: drives MCP requests through the newline-delimited
//! JSON-RPC transport that stdio uses, with the core client using an
//! in-memory Bazarr transport.
//!
//! The wire helpers ([`McpConnection`], [`modern_request`], [`result_of`])
//! write raw JSON-RPC into an in-memory pipe served by [`AppTools`], so a
//! request takes the same path a real stdio client's does: params
//! deserialization, [`rmcp::ServerHandler::call_tool`], the
//! confirmation gate and redaction. [`ToolHarness`] builds on them to call one
//! tool by name and inspect both its result and the upstream requests it sent.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use bazarr_core::Method;
use bazarr_core::testing::{Canned, InMemory, Recorded};
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{
    AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf, WriteHalf,
};
use tokio::sync::Mutex;

use crate::config::ConfirmDestructive;
use crate::tools::{AppTools, Settings};

/// The 2026-07-28 protocol version, the first with stateless requests.
pub(crate) const V_MODERN: &str = "2026-07-28";

/// The settings [`tools_over`] serves with: every tool, confirmation required,
/// and a 1 MiB response budget.
pub(crate) const SETTINGS: Settings = Settings {
    read_only: false,
    confirm_destructive: ConfirmDestructive::Require,
    max_response_bytes: 1024 * 1024,
};

/// Tools whose core client shares `memory`'s responses and request history.
pub(crate) fn tools_over(memory: &InMemory) -> AppTools {
    tools_with(memory, SETTINGS)
}

/// [`tools_over`] with `settings`.
pub(crate) fn tools_with(memory: &InMemory, settings: Settings) -> AppTools {
    AppTools::new(memory.client(), settings)
}

/// The client end of one MCP connection to `tools`, served over an in-memory
/// pipe the way [`crate::stdio::serve`] serves standard input and output.
pub(crate) struct McpConnection {
    writer: WriteHalf<DuplexStream>,
    lines: Lines<BufReader<ReadHalf<DuplexStream>>>,
}

impl McpConnection {
    /// Serves `tools` on a fresh pipe and returns its client end. The server
    /// task ends when the connection is dropped.
    pub(crate) fn open(tools: AppTools) -> Self {
        let (client, server) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move {
            // A failed handshake is visible to the test as a JSON-RPC error
            // or a closed pipe, so the error itself is not needed here.
            if let Ok(running) = tools.serve(server).await {
                drop(running.waiting().await);
            }
        });
        let (reader, writer) = tokio::io::split(client);
        Self {
            writer,
            lines: BufReader::new(reader).lines(),
        }
    }

    /// Connection whose core client uses the in-memory transport.
    pub(crate) fn over(memory: &InMemory) -> Self {
        Self::open(tools_over(memory))
    }

    /// Sends one JSON-RPC message without waiting for a reply, as for a
    /// notification.
    pub(crate) async fn notify(&mut self, body: Value) {
        let mut line = body.to_string();
        line.push('\n');
        self.writer
            .write_all(line.as_bytes())
            .await
            .expect("server is reading");
    }

    /// Reads the next JSON-RPC message written by the server.
    pub(crate) async fn next_message(&mut self) -> Value {
        let line = self
            .lines
            .next_line()
            .await
            .expect("pipe reads")
            .expect("server closed the connection unexpectedly");
        serde_json::from_str(&line).expect("server writes JSON")
    }

    /// Sends one JSON-RPC request and returns the response carrying its `id`,
    /// skipping any notifications the server sends first.
    pub(crate) async fn request(&mut self, body: Value) -> Value {
        let id = body["id"].clone();
        self.notify(body).await;
        loop {
            let message = self.next_message().await;
            if message["id"] == id {
                return message;
            }
        }
    }
}

/// A stateless 2026-07-28 request. It carries its own lifecycle metadata in
/// `_meta` instead of relying on an `initialize` handshake (SEP-2575).
pub(crate) fn modern_request(
    id: u64,
    method: &str,
    mut params: Value,
    client_capabilities: &Value,
) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": V_MODERN,
        "io.modelcontextprotocol/clientInfo": { "name": "wire-test", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": client_capabilities
    });
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params
    })
}

/// Parses a recorded fixture body, such as
/// [`fixtures::SYSTEM_PING`](bazarr_core::testing::fixtures::SYSTEM_PING).
pub(crate) fn fixture_json(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

/// The `result` of a JSON-RPC response, which must not be an error.
pub(crate) fn result_of(response: &Value) -> Value {
    response
        .get("result")
        .unwrap_or_else(|| panic!("no result in response: {response}"))
        .clone()
}

/// A tool-call harness: an MCP connection whose core client talks to a
/// Bazarr in-memory transport, called as a 2026-07-28 client that does not declare
/// elicitation.
///
/// Confirmation is explicitly disabled so every call runs the tool body.
/// The confirmation policy has its own tests in the pipeline wire tests.
pub(crate) struct ToolHarness {
    upstream: InMemory,
    connection: Mutex<McpConnection>,
    next_id: AtomicU64,
}

impl ToolHarness {
    /// Starts an in-memory Bazarr transport and an MCP server using it.
    pub(crate) fn start() -> Self {
        Self::with(Settings {
            confirm_destructive: ConfirmDestructive::Off,
            ..SETTINGS
        })
    }

    /// [`start`](Self::start) with the server's `settings`.
    pub(crate) fn with(settings: Settings) -> Self {
        let upstream = InMemory::new();
        let connection = Mutex::new(McpConnection::open(tools_with(&upstream, settings)));
        Self {
            upstream,
            connection,
            next_id: AtomicU64::new(1),
        }
    }

    /// Supplies the canned response for `method` on `route`.
    pub(crate) fn respond(&self, method: Method, route: &'static str, response: Canned) {
        self.upstream.respond(method, route, response);
    }

    /// Answers `method` on `route` with an empty `204`.
    pub(crate) fn respond_no_content(&self, method: Method, route: &'static str) {
        self.respond(method, route, Canned::no_content());
    }

    /// Answers `method` on `route` with a recorded fixture `body`, such as
    /// [`fixtures::SYSTEM_PING`](bazarr_core::testing::fixtures::SYSTEM_PING).
    pub(crate) fn respond_fixture(&self, method: Method, route: &'static str, body: &'static str) {
        self.respond(method, route, Canned::ok(body));
    }

    /// Answers `method` on `route` with the JSON `body`.
    pub(crate) fn respond_json(&self, method: Method, route: &'static str, body: &Value) {
        self.respond(method, route, Canned::json(body));
    }

    /// Calls `tool` with `arguments` through `tools/call` and returns its
    /// result.
    pub(crate) async fn call(&self, tool: &str, arguments: Value) -> ToolResult {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let request = modern_request(
            id,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
            &json!({}),
        );
        let response = self.connection.lock().await.request(request).await;
        let result = result_of(&response);
        assert_eq!(
            result["resultType"], "complete",
            "{tool} did not complete: {result}"
        );
        ToolResult(result)
    }

    /// Asserts exactly one upstream request equal to the typed core call.
    pub(crate) fn expect_request(&self, expected: Recorded) {
        assert_eq!(self.upstream.requests(), vec![expected]);
    }

    /// Returns the recorded upstream requests for assertions on their bodies.
    pub(crate) fn recorded_requests(&self) -> Vec<Recorded> {
        self.upstream.requests()
    }

    /// Asserts the core client made no upstream request.
    pub(crate) fn expect_no_requests(&self) {
        assert_eq!(self.upstream.requests(), Vec::<Recorded>::new());
    }
}

/// A completed `tools/call` result as the client received it.
#[derive(Debug)]
pub(crate) struct ToolResult(Value);

impl ToolResult {
    /// Whether the result is flagged `isError`.
    pub(crate) fn is_error(&self) -> bool {
        self.0["isError"] == true
    }

    /// The whole result as the client received it.
    pub(crate) fn raw(&self) -> &Value {
        &self.0
    }

    /// The `structuredContent` of a successful result.
    pub(crate) fn structured(&self) -> &Value {
        assert!(!self.is_error(), "tool call failed: {}", self.0);
        let structured = &self.0["structuredContent"];
        assert!(
            structured.is_object(),
            "result has no structuredContent: {}",
            self.0
        );
        structured
    }

    /// Asserts the result is a successful receipt equal to `expected`.
    ///
    /// A queued receipt, and only a queued one, carries a second text block
    /// pointing at the jobs list.
    pub(crate) fn assert_receipt(&self, expected: &Value) {
        assert_eq!(self.structured(), expected, "unexpected receipt");
        let texts: Vec<&str> = self.0["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|block| block["text"].as_str())
            .collect();
        let queued = expected["queued"] == true;
        assert_eq!(
            texts.len(),
            if queued { 2 } else { 1 },
            "a queued receipt, and only a queued one, adds the jobs hint: {texts:?}"
        );
        if queued {
            assert!(
                texts
                    .last()
                    .is_some_and(|text| text.contains("bazarr_list_system_jobs")),
                "the hint must name the jobs tool: {texts:?}"
            );
        }
    }

    /// The text of an error result, which must have no `structuredContent`.
    pub(crate) fn error_text(&self) -> String {
        assert!(self.is_error(), "expected an error result: {}", self.0);
        assert!(
            self.0.get("structuredContent").is_none(),
            "error result carries structuredContent: {}",
            self.0
        );
        self.0["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A uniquely named directory under the system temp dir, removed on drop.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("bazarr-mcp-upload-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }

    /// Writes arbitrary file contents under this directory and returns its path.
    pub(crate) fn write(&self, name: &str, contents: &str) -> PathBuf {
        let file = self.0.join(name);
        std::fs::write(&file, contents).unwrap();
        file
    }

    /// Writes a small subtitle file named `name` and returns its path.
    pub(crate) fn subtitle(&self, name: &str) -> PathBuf {
        let file = self.0.join(name);
        std::fs::write(&file, SUBTITLE_BYTES).unwrap();
        file
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// The contents [`TempDir::subtitle`] writes.
pub(crate) const SUBTITLE_BYTES: &[u8] = b"1\n00:00:01,000 --> 00:00:02,000\nhi\n";
