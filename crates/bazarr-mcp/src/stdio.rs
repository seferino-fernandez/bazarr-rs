//! Serves MCP over standard input and standard output.

use rmcp::ServiceExt;
use rmcp::service::QuitReason;

use crate::config::ServerConfig;
use crate::tools::{AppTools, Settings};

/// Builds the stdio tool handler with the configured response limit and safety switches.
pub(crate) fn build_tools(config: &ServerConfig, client: bazarr_core::BazarrClient) -> AppTools {
    AppTools::new(
        client,
        Settings {
            read_only: config.mcp.read_only,
            confirm_destructive: config.mcp.confirm_destructive,
            max_response_bytes: config.mcp.max_response_bytes,
        },
    )
}

/// Serves MCP requests over standard input and standard output.
///
/// # Errors
///
/// Returns an error when the MCP service cannot start, or one of its tasks
/// crashes.
pub(crate) async fn serve(
    config: &ServerConfig,
    api_client: bazarr_core::BazarrClient,
) -> anyhow::Result<()> {
    let tools = build_tools(config, api_client);
    let service = tools.serve(rmcp::transport::io::stdio()).await?;
    stopped(service.waiting().await?)
}

/// The outcome of a server that stopped for `reason`: a failure only when one
/// of its own tasks crashed.
fn stopped(reason: QuitReason) -> anyhow::Result<()> {
    if let QuitReason::JoinError(error) = reason {
        anyhow::bail!("the server stopped after an internal failure: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rmcp::service::QuitReason;

    use super::stopped;

    #[tokio::test]
    async fn a_crashed_server_task_is_a_failure() {
        let task = tokio::spawn(std::future::pending::<()>());
        task.abort();
        let crash = QuitReason::JoinError(task.await.unwrap_err());
        assert!(stopped(crash).is_err());
        stopped(QuitReason::Closed).unwrap();
    }
}

#[cfg(test)]
mod wire_tests {
    use bazarr_core::testing::InMemory;
    use serde_json::json;

    use crate::config::ConfirmDestructive;
    use crate::test_support::{McpConnection, modern_request, result_of, tools_over};

    use super::{ServerConfig, build_tools};

    fn build_tools_config() -> ServerConfig {
        ServerConfig {
            core: bazarr_core::Config {
                api_key: Some(bazarr_core::SecretString::from("test-key")),
                base_url: bazarr_core::BaseUrl::parse("http://127.0.0.1:1").unwrap(),
                ..bazarr_core::Config::default()
            },
            ..ServerConfig::default()
        }
    }

    #[tokio::test]
    async fn build_tools_read_only_enabled_filters_served_catalog() {
        let mut config = build_tools_config();
        config.mcp.read_only = true;
        let client = bazarr_core::BazarrClient::from_config(&config.core).unwrap();
        let mut connection = McpConnection::open(build_tools(&config, client));
        let mut plain = McpConnection::open(tools_over(&InMemory::new()));
        let response = connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let plain_response = plain
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let result = result_of(&response);
        let plain_result = result_of(&plain_response);
        let tools = result["tools"].as_array().unwrap();
        assert_ne!(tools.as_slice(), [] as [serde_json::Value; 0]);
        assert!(tools.len() < plain_result["tools"].as_array().unwrap().len());
        for tool in tools {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
        }
    }

    #[tokio::test]
    async fn build_tools_read_only_disabled_preserves_served_catalog() {
        let mut config = build_tools_config();
        config.mcp.read_only = false;
        let client = bazarr_core::BazarrClient::from_config(&config.core).unwrap();
        let mut connection = McpConnection::open(build_tools(&config, client));
        let mut plain = McpConnection::open(tools_over(&InMemory::new()));
        let response = connection
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let plain_response = plain
            .request(modern_request(1, "tools/list", json!({}), &json!({})))
            .await;
        let result = result_of(&response);
        let plain_result = result_of(&plain_response);
        assert!(plain_result["tools"].is_array());
        assert_eq!(result["tools"], plain_result["tools"]);
    }

    #[tokio::test]
    async fn build_tools_confirm_destructive_enabled_requires_input() {
        let mut config = build_tools_config();
        config.mcp.confirm_destructive = ConfirmDestructive::Require;
        let client = bazarr_core::BazarrClient::from_config(&config.core).unwrap();
        let mut connection = McpConnection::open(build_tools(&config, client));
        let response = connection
            .request(modern_request(
                3,
                "tools/call",
                json!({ "name": "bazarr_clear_system_logs" }),
                &json!({ "elicitation": {} }),
            ))
            .await;
        assert_eq!(result_of(&response)["resultType"], "input_required");
    }

    #[tokio::test]
    async fn build_tools_confirm_destructive_disabled_completes() {
        let mut config = build_tools_config();
        config.mcp.confirm_destructive = ConfirmDestructive::Off;
        let client = bazarr_core::BazarrClient::from_config(&config.core).unwrap();
        let mut connection = McpConnection::open(build_tools(&config, client));
        let response = connection
            .request(modern_request(
                3,
                "tools/call",
                json!({ "name": "bazarr_clear_system_logs" }),
                &json!({ "elicitation": {} }),
            ))
            .await;
        let result = result_of(&response);
        assert_ne!(result["resultType"], "input_required");
        assert_eq!(result["resultType"], "complete");
    }
}
