use crate::llm::local_tools::LocalToolRegistry;
use anyhow;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpService,
};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars,
    service::RequestContext,
    tool, tool_handler, tool_router, ErrorData as McpError, RoleServer, ServerHandler,
};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const BIND_ADDRESS: &str = "127.0.0.1:8000";

/// MCP Server Manager that handles the streamable HTTP server
pub struct McpServerManager {
    app_handle: AppHandle,
    server_handle: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    cancellation_token: CancellationToken,
    is_running: Arc<RwLock<bool>>,
}

impl McpServerManager {
    pub fn new(app_handle: AppHandle) -> Self {
        Self {
            app_handle,
            server_handle: Arc::new(RwLock::new(None)),
            cancellation_token: CancellationToken::new(),
            is_running: Arc::new(RwLock::new(false)),
        }
    }

    /// Check if the server is currently running
    pub async fn is_running(&self) -> bool {
        *self.is_running.read().await
    }

    /// Start the MCP server in the background
    pub async fn start(&self) -> anyhow::Result<()> {
        // Check if server is already running
        if *self.is_running.read().await {
            return Err(anyhow::anyhow!("MCP Server is already running"));
        }

        // Create a new cancellation token for this server instance
        let cancellation_token = CancellationToken::new();

        let app_handle = self.app_handle.clone();
        let token = cancellation_token.clone();
        let is_running = self.is_running.clone();

        let handle = tokio::spawn(async move {
            if let Err(e) = Self::run_server(app_handle, token).await {
                tracing::error!("MCP Server error: {}", e);
            }
            // Mark as not running when task completes
            *is_running.write().await = false;
        });

        // Store the handle and mark as running
        *self.server_handle.write().await = Some(handle);
        *self.is_running.write().await = true;

        tracing::info!("MCP Server started in background");
        Ok(())
    }

    /// Stop the MCP server
    pub async fn stop(&self) -> anyhow::Result<()> {
        if !*self.is_running.read().await {
            return Err(anyhow::anyhow!("MCP Server is not running"));
        }

        // Signal cancellation
        self.cancellation_token.cancel();

        // Wait for the server task to complete
        if let Some(handle) = self.server_handle.write().await.take() {
            if let Err(e) = handle.await {
                tracing::error!("Error waiting for MCP server to stop: {}", e);
            }
        }

        *self.is_running.write().await = false;
        tracing::info!("MCP Server stopped");
        Ok(())
    }

    /// Internal method to run the server
    async fn run_server(
        app_handle: AppHandle,
        cancellation_token: CancellationToken,
    ) -> anyhow::Result<()> {
        // Initialize tracing if not already done
        tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "debug".to_string().into()),
            )
            .with(tracing_subscriber::fmt::layer())
            .try_init()
            .ok(); // Ignore error if already initialized

        let service = StreamableHttpService::new(
            move || Ok(LoycaServer::new(app_handle.clone())),
            LocalSessionManager::default().into(),
            Default::default(),
        );

        let router = axum::Router::new().nest_service("/mcp", service);
        let tcp_listener = tokio::net::TcpListener::bind(BIND_ADDRESS).await?;

        tracing::info!("MCP Server starting on {}", BIND_ADDRESS);

        let _ = axum::serve(tcp_listener, router)
            .with_graceful_shutdown(async move {
                cancellation_token.cancelled().await;
                tracing::info!("MCP Server shutdown signal received");
            })
            .await;
        Ok(())
    }
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SemanticSearchArgs {
    /// The search query to find similar content
    pub query: String,
    /// Number of hours to look back (optional, defaults to system default)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_ago: Option<u32>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct OcrArgs {
    /// The ID of the screenshot to perform OCR on
    pub screenshot_id: u32,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct SearchAnalysisArgs {
    /// The search query to analyze
    pub query: String,
    /// Type of search: 'screenshots', 'intentions', or 'both'
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_type: Option<String>,
}

/// Main server implementation that integrates local tools
#[derive(Clone)]
pub struct LoycaServer {
    app_handle: AppHandle,
    tool_router: ToolRouter<LoycaServer>,
    // Keep track of async operations state if needed
    state: Arc<Mutex<ServerState>>,
}

#[derive(Debug, Default)]
struct ServerState {
    // Add any server state here if needed
    request_count: u64,
}

#[tool_router]
impl LoycaServer {
    pub fn new(app_handle: AppHandle) -> Self {
        Self {
            app_handle,
            tool_router: Self::tool_router(),
            state: Arc::new(Mutex::new(ServerState::default())),
        }
    }

    #[tool(
        description = "Perform semantic search on screenshot descriptions to find relevant visual content"
    )]
    async fn semantic_search_screenshots(
        &self,
        Parameters(args): Parameters<SemanticSearchArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _hours_ago = args.hours_ago.unwrap_or(24); // Default to 24 hours

        match LocalToolRegistry::try_call_async(
            "semantic_search_screenshots",
            Some(&{
                let mut map = Map::new();
                map.insert("query".to_string(), Value::String(args.query));
                map
            }),
            &self.app_handle,
        )
        .await
        {
            Some(result) => {
                if let Some(error) = result.get("error") {
                    return Err(McpError::internal_error(
                        "search_failed",
                        Some(json!({ "error": error })),
                    ));
                }

                let content = result
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("No results found");

                Ok(CallToolResult::success(vec![Content::text(content)]))
            }
            None => Err(McpError::internal_error(
                "tool_not_found",
                Some(json!({ "tool": "semantic_search_screenshots" })),
            )),
        }
    }

    #[tool(
        description = "Perform OCR (Optical Character Recognition) on a screenshot using its ID"
    )]
    async fn ocr_screenshot(
        &self,
        Parameters(args): Parameters<OcrArgs>,
    ) -> Result<CallToolResult, McpError> {
        match LocalToolRegistry::try_call_async(
            "ocr_screenshot",
            Some(&{
                let mut map = Map::new();
                map.insert(
                    "screenshot_id".to_string(),
                    Value::Number(args.screenshot_id.into()),
                );
                map
            }),
            &self.app_handle,
        )
        .await
        {
            Some(result) => {
                if let Some(error) = result.get("error") {
                    return Err(McpError::internal_error(
                        "ocr_failed",
                        Some(json!({ "error": error })),
                    ));
                }

                let content = result
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("No text found");

                Ok(CallToolResult::success(vec![Content::text(content)]))
            }
            None => Err(McpError::internal_error(
                "tool_not_found",
                Some(json!({ "tool": "ocr_screenshot" })),
            )),
        }
    }

    #[tool(description = "Get server status and available tools information")]
    async fn get_server_status(&self) -> Result<CallToolResult, McpError> {
        let mut state = self.state.lock().await;
        state.request_count += 1;

        let local_tools = LocalToolRegistry::tools();
        let status = json!({
            "status": "running",
            "request_count": state.request_count,
            "available_tools": local_tools.len(),
            "tools": local_tools.iter().map(|t| &t.function.name).collect::<Vec<_>>(),
            "bind_address": BIND_ADDRESS
        });

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&status).unwrap(),
        )]))
    }
}

#[tool_handler]
impl ServerHandler for LoycaServer {
    fn get_info(&self) -> ServerInfo {
        let local_tools = LocalToolRegistry::tools();

        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder()
                .enable_resources()
                .enable_tools()
                .build(),
            server_info: Implementation {
                name: "loyca-mcp-server".to_string(),
                version: "1.0.0".to_string(),
                title: Some("Loyca MCP Server".to_string()),
                website_url: None,
                icons: None,
            },
            instructions: Some(format!(
                "Loyca MCP Server provides semantic search and OCR capabilities for activity history. Available tools: {}. Use semantic_search_screenshots for visual content, ocr_screenshot for text extraction, and get_server_status for server info.",
                local_tools.iter().map(|t| t.function.name.as_str()).collect::<Vec<_>>().join(", ")
            )),
        }
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParam>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        Ok(ListResourcesResult {
            resources: vec![
                RawResource::new("loyca://status", "Server Status".to_string()).no_annotation(),
                RawResource::new("loyca://tools", "Available Tools".to_string()).no_annotation(),
            ],
            next_cursor: None,
        })
    }

    async fn read_resource(
        &self,
        ReadResourceRequestParam { uri }: ReadResourceRequestParam,
        _: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResult, McpError> {
        match uri.as_str() {
            "loyca://status" => {
                let state = self.state.lock().await;
                let status = json!({
                    "server": "loyca-mcp-server",
                    "version": "1.0.0",
                    "status": "running",
                    "request_count": state.request_count,
                    "bind_address": BIND_ADDRESS
                });

                Ok(ReadResourceResult {
                    contents: vec![ResourceContents::text(
                        serde_json::to_string_pretty(&status).unwrap(),
                        uri,
                    )],
                })
            }
            "loyca://tools" => {
                let local_tools = LocalToolRegistry::tools();
                let tools_info = local_tools
                    .iter()
                    .map(|t| {
                        json!({
                            "name": t.function.name,
                            "description": t.function.description,
                            "parameters": t.function.parameters
                        })
                    })
                    .collect::<Vec<_>>();

                Ok(ReadResourceResult {
                    contents: vec![ResourceContents::text(
                        serde_json::to_string_pretty(&tools_info).unwrap(),
                        uri,
                    )],
                })
            }
            _ => Err(McpError::resource_not_found(
                "resource_not_found",
                Some(json!({ "uri": uri })),
            )),
        }
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParam>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, McpError> {
        Ok(ListResourceTemplatesResult {
            next_cursor: None,
            resource_templates: Vec::new(),
        })
    }

    async fn initialize(
        &self,
        _request: InitializeRequestParam,
        context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, McpError> {
        if let Some(http_request_part) = context.extensions.get::<axum::http::request::Parts>() {
            let initialize_headers = &http_request_part.headers;
            let initialize_uri = &http_request_part.uri;
            tracing::info!(?initialize_headers, %initialize_uri, "Loyca MCP server initialized");
        }

        // Increment request count on initialization
        {
            let mut state = self.state.lock().await;
            state.request_count += 1;
        }

        Ok(self.get_info())
    }
}

// Tauri commands for MCP server management
#[tauri::command]
pub async fn start_mcp_server(app_handle: AppHandle) -> Result<String, String> {
    let manager = app_handle.state::<Arc<McpServerManager>>();

    match manager.start().await {
        Ok(()) => Ok(format!(
            "MCP Server started successfully on {}",
            BIND_ADDRESS
        )),
        Err(e) => Err(format!("Failed to start MCP Server: {}", e)),
    }
}

#[tauri::command]
pub async fn stop_mcp_server(app_handle: AppHandle) -> Result<String, String> {
    let manager = app_handle.state::<Arc<McpServerManager>>();

    match manager.stop().await {
        Ok(()) => Ok("MCP Server stopped successfully".to_string()),
        Err(e) => Err(format!("Failed to stop MCP Server: {}", e)),
    }
}

#[tauri::command]
pub async fn get_mcp_server_status(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let manager = app_handle.state::<Arc<McpServerManager>>();
    let is_running = manager.is_running().await;

    Ok(serde_json::json!({
        "running": is_running,
        "bind_address": BIND_ADDRESS,
        "server_info": {
            "name": "loyca-mcp-server",
            "version": "1.0.0"
        }
    }))
}
