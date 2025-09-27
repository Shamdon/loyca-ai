use anyhow::Result;
use futures::future::join_all;
use rmcp::{service::RunningService, transport::ConfigureCommandExt, RoleClient, ServiceExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::RwLock;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    #[serde(default)]
    pub envs: HashMap<String, String>,
}

impl McpServerConfig {
    /// Creates a new server configuration.
    pub fn new(
        name: impl Into<String>,
        command: impl Into<String>,
        args: Vec<impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            command: command.into(),
            args: args.into_iter().map(|s| s.into()).collect(),
            envs: HashMap::new(),
        }
    }

    /// Adds environment variables to the configuration.
    pub fn with_envs(mut self, envs: HashMap<String, String>) -> Self {
        self.envs = envs;
        self
    }

    /// Starts the server process and establishes an RMCP connection.
    async fn start(&self) -> Result<RunningService<RoleClient, ()>> {
        let transport = rmcp::transport::child_process::TokioChildProcess::new(
            Command::new(&self.command).configure(|cmd| {
                cmd.args(&self.args)
                    .envs(&self.envs)
                    .stderr(Stdio::inherit())
                    .stdout(Stdio::inherit());
            }),
        )?;

        let client = ().serve(transport).await?;
        Ok(client)
    }
}

struct ManagedServer {
    config: McpServerConfig,
    client: RunningService<RoleClient, ()>,
}

/// Manages a collection of running MCP servers.
///
/// `McpManager` is a thread-safe, cloneable handle to the shared state of the servers.
#[derive(Clone, Default)]
pub struct McpManager {
    servers: Arc<RwLock<HashMap<String, ManagedServer>>>,
}

impl McpManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds and starts a new MCP server based on the provided configuration.
    pub async fn add_server(&self, config: McpServerConfig) -> Result<()> {
        let name = config.name.clone();
        let mut servers = self.servers.write().await;

        if servers.contains_key(&name) {
            return Err(anyhow::anyhow!(
                "Server with name '{}' already exists",
                name
            ));
        }

        let client = config.start().await?;
        let server = ManagedServer { config, client };
        servers.insert(name, server);

        Ok(())
    }

    /// Stops and removes a server by its name.
    pub async fn remove_server(&self, name: &str) -> Result<()> {
        let mut servers = self.servers.write().await;
        if servers.remove(name).is_some() {
            Ok(())
        } else {
            Err(anyhow::anyhow!("Server '{}' not found", name))
        }
    }

    /// Returns a list of names of all currently running servers.
    pub async fn list_servers(&self) -> Vec<String> {
        self.servers.read().await.keys().cloned().collect()
    }

    /// Retrieves a copy of the configuration for a specific server.
    pub async fn get_server_config(&self, name: &str) -> Option<McpServerConfig> {
        self.servers
            .read()
            .await
            .get(name)
            .map(|s| s.config.clone())
    }

    /// Checks if a server with the given name is currently running.
    pub async fn is_server_running(&self, name: &str) -> bool {
        self.servers.read().await.contains_key(name)
    }

    /// Shuts down and removes all running servers.
    pub async fn shutdown_all(&self) {
        self.servers.write().await.clear();
    }

    /// Lists the available tools for a specific server.
    pub async fn list_tools(&self, server_name: &str) -> Result<Vec<rmcp::model::Tool>> {
        let servers = self.servers.read().await;
        let server = servers
            .get(server_name)
            .ok_or_else(|| anyhow::anyhow!("Server '{}' not found", server_name))?;

        let tools = server.client.list_tools(Default::default()).await?;
        Ok(tools.tools)
    }

    /// Retrieves all tools from all running servers concurrently.
    pub async fn get_all_tools(&self) -> Result<HashMap<String, Vec<rmcp::model::Tool>>> {
        let servers = self.servers.read().await;

        let futures = servers.iter().map(|(name, server)| async move {
            server
                .client
                .list_tools(Default::default())
                .await
                .map(|tools| (name.clone(), tools.tools))
        });

        let results: Vec<_> = join_all(futures).await;
        results
            .into_iter()
            .map(|result| result.map_err(Into::into))
            .collect()
    }

    /// Finds the configuration of the first server that provides a specific tool.
    async fn find_server_by_tool(&self, tool_name: &str) -> Result<Option<McpServerConfig>> {
        let servers = self.servers.read().await;

        for server in servers.values() {
            match server.client.list_tools(Default::default()).await {
                Ok(tool_list) => {
                    if tool_list
                        .tools
                        .iter()
                        .any(|tool| tool.name.as_ref() == tool_name)
                    {
                        return Ok(Some(server.config.clone()));
                    }
                }
                Err(e) => {
                    // Propagate errors from the client call, as a failing server
                    // could be the one that holds the tool.
                    return Err(e.into());
                }
            }
        }

        // If the loop completes, no server had the tool.
        Ok(None)
    }

    /// Calls a specific tool on a specific server with the given arguments.
    pub async fn call_tool(
        &self,
        tool_name: &str,
        arguments: Option<serde_json::Map<String, serde_json::Value>>,
    ) -> Result<rmcp::model::CallToolResult> {
        let Some(server_info) = self.find_server_by_tool(tool_name).await? else {
            return Err(anyhow::anyhow!("No server found for tool '{}'", tool_name));
        };

        let servers = self.servers.read().await;
        let server = servers
            .get(&server_info.name)
            .ok_or_else(|| anyhow::anyhow!("Server '{}' not found", server_info.name))?;

        let result = server
            .client
            .call_tool(rmcp::model::CallToolRequestParam {
                name: tool_name.to_string().into(),
                arguments,
            })
            .await?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use std::iter::Map;

    use super::*;
    use anyhow::Result;
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    #[tokio::test]
    async fn test_mcp_client_manager() -> Result<()> {
        // Initialize logging
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| format!("info,{}=debug", env!("CARGO_CRATE_NAME")).into()),
            )
            .with(tracing_subscriber::fmt::layer())
            .init();

        println!("🚀 Starting MCP client manager test");

        let manager = McpManager::new();

        // Create filesystem server config
        let config = McpServerConfig::new(
            "filesystem",
            "npx",
            vec!["-y", "@modelcontextprotocol/server-filesystem", "."],
        );

        // Add server
        println!("📦 Adding filesystem server...");
        manager.add_server(config).await?;

        // Verify server is running
        assert!(manager.is_server_running("filesystem").await);
        println!("✅ Filesystem server is running");

        // Test the server through the manager's public API
        println!("🔍 Testing filesystem server via manager...");

        // List tools
        let tools = manager.list_tools("filesystem").await?;
        println!("🔧 Available tools count: {}", tools.len());
        assert!(!tools.is_empty());

        let json_str = r#"{ "path": "." }"#;
        let args: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json_str)?;

        // Test list_allowed_directories
        let allowed_dirs_result = manager.call_tool("list_directory", Some(args)).await?;
        println!("📊 Allowed directories: {:?}", allowed_dirs_result);

        // List all servers
        let servers = manager.list_servers().await;
        println!("📋 Active servers: {:?}", servers);
        assert_eq!(servers.len(), 1);
        assert!(servers.contains(&"filesystem".to_string()));

        // Remove server
        println!("🧹 Removing filesystem server...");
        manager.remove_server("filesystem").await?;
        println!("✅ Server removal completed");

        // Verify server is removed
        let is_running = manager.is_server_running("filesystem").await;
        let remaining_servers = manager.list_servers().await;
        println!("📋 Remaining servers: {:?}", remaining_servers);

        assert!(!is_running);
        assert!(remaining_servers.is_empty());
        println!("✅ Filesystem server removed successfully");

        println!("✅ MCP client manager test completed successfully!");
        Ok(())
    }
}
