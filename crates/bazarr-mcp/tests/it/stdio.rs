//! The `bazarr-mcp` binary served over real standard input and output.

use std::io::{BufRead, BufReader, Lines, Write};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

use bazarr_catalog::{McpOperation, Visitor, visit};
use serde_json::{Value, json};

use crate::common::process;

/// A running server, killed when dropped so a failed assertion never leaves
/// it behind.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Lines<BufReader<ChildStdout>>,
}

impl Server {
    /// Starts `bazarr-mcp` with an API key and a base URL nothing listens on.
    fn start() -> Self {
        let mut child = process("bazarr-mcp")
            .env("BAZARR_API_KEY", "test-key")
            .env("BAZARR_BASE_URL", "http://127.0.0.1:1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap()).lines();
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn send(&mut self, message: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    /// Sends the request `message` and returns the response with its `id`.
    fn request(&mut self, message: &Value) -> Value {
        self.send(message);
        loop {
            let line = self.stdout.next().unwrap().unwrap();
            let response: Value = serde_json::from_str(&line).unwrap();
            if response.get("id") == message.get("id") {
                return response;
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // The child may already have exited; either way nothing is left to do.
        drop(self.child.kill());
        drop(self.child.wait());
    }
}

/// The number of tools the catalogue gives the MCP server.
fn catalogue_tools() -> usize {
    struct Count(usize);
    impl Visitor for Count {
        fn mcp<O: McpOperation>(&mut self) {
            self.0 = self.0.saturating_add(1);
        }
    }
    let mut count = Count(0);
    visit(&mut count);
    count.0
}

#[test]
fn the_binary_lists_every_tool_and_exits_when_stdin_closes() {
    let mut server = Server::start();
    let initialized = server.request(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "stdio-test", "version": "0" }
        }
    }));
    assert!(initialized.get("result").is_some(), "{initialized}");
    server.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let listed = server.request(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let tools = listed["result"]["tools"].as_array().map(Vec::len);
    assert_eq!(tools, Some(catalogue_tools()), "{listed}");

    drop(server.stdin.take());
    let status = server.child.wait().unwrap();
    assert!(status.success(), "{status}");
}
