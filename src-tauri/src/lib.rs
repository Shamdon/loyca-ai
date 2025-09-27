use contextual_bandit::{manager as cb_manager, notifications};
use embedding::service::EmbeddingManager;
use llm::mcp::{McpManager, McpServerConfig};
use screenshots::Screen;
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
mod background_tasks;
mod constants;
mod contextual_bandit;
mod embedding;
mod llm;
mod sql;
mod types;
mod utils;
mod window_manager;

#[tauri::command]
async fn add_app_info() -> Result<String, String> {
    let window_info = window_manager::get_active_window_info()
        .map_err(|e| format!("Failed to get active window info: {}", e))?;

    match sql::add_app(window_info.pid, &window_info.process_name) {
        Ok(id) => {
            #[cfg(debug_assertions)]
            println!("Debug: Added app info for pid {}", window_info.pid);
            Ok(id.to_string())
        }

        Err(e) => {
            #[cfg(debug_assertions)]
            println!("Failed to add app info: {}", e);

            return Err(format!("Failed to add app info: {}", e));
        }
    }
}

#[tauri::command]
async fn create_avatar_window(app_handle: AppHandle) -> Result<(), String> {
    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;
    let screen = screens.first().ok_or("No screens found")?;

    let avatar_width = 200.0;
    let avatar_height = 250.0;
    let margin = 20.0;

    // bottom right corner
    let x_position = screen.display_info.width as f64 - avatar_width - margin;
    let y_position = screen.display_info.height as f64 - avatar_height - margin;

    WebviewWindowBuilder::new(&app_handle, "avatar", WebviewUrl::App("/avatar".into()))
        .title("Avatar")
        .inner_size(avatar_width, avatar_height)
        .position(x_position, y_position)
        // .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .transparent(true)
        .shadow(false)
        .build()
        .map_err(|e| format!("Failed to create avatar window: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn create_main_window(app_handle: AppHandle) -> Result<(), String> {
    // Check if main window already exists
    if let Some(main_window) = app_handle.get_webview_window("main") {
        // Window exists, just focus it
        main_window
            .set_focus()
            .map_err(|e| format!("Failed to focus main window: {}", e))?;
        return Ok(());
    }

    // Create new main window
    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;
    let screen = screens.first().ok_or("No screens found")?;

    let window_width = 800.0;
    let window_height = 1000.0;

    // Center the window
    let x_position = (screen.display_info.width as f64 - window_width) / 2.0;
    let y_position = (screen.display_info.height as f64 - window_height) / 2.0;

    WebviewWindowBuilder::new(&app_handle, "main", WebviewUrl::App("/".into()))
        .title("Loyca.ai - Configuration")
        .inner_size(window_width, window_height)
        .position(x_position, y_position)
        .resizable(true)
        .decorations(true)
        .always_on_top(false)
        .skip_taskbar(false)
        .transparent(false)
        .shadow(true)
        .build()
        .map_err(|e| format!("Failed to create main window: {}", e))?;

    Ok(())
}

#[tauri::command]
async fn close_app(app_handle: AppHandle) -> Result<(), String> {
    // Close avatar window if it exists
    if let Some(avatar_window) = app_handle.get_webview_window("avatar") {
        avatar_window
            .close()
            .map_err(|e| format!("Failed to close avatar window: {}", e))?;
    }

    // Close main window if it exists
    if let Some(main_window) = app_handle.get_webview_window("main") {
        main_window
            .close()
            .map_err(|e| format!("Failed to close main window: {}", e))?;
    }

    // Shutdown all MCP clients
    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager.shutdown_all().await;

    cb_manager::save_bandit_agent()?;

    Ok(())
}

#[tauri::command]
fn resize_avatar_window(width: f64, height: f64, window: tauri::Window) -> Result<(), String> {
    let scale_factor = window.scale_factor().map_err(|e| e.to_string())?;

    let current_pos = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale_factor);

    let current_size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale_factor);

    let right_edge = current_pos.x + current_size.width;
    let bottom_edge = current_pos.y + current_size.height;

    let new_pos = tauri::LogicalPosition {
        x: right_edge - width,
        y: bottom_edge - height,
    };

    let new_size = tauri::LogicalSize { width, height };

    window.set_size(new_size).map_err(|e| e.to_string())?;
    window.set_position(new_pos).map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
async fn get_global_config() -> Result<sql::sql_types::GlobalConfig, String> {
    let config = sql::get_config()?;
    Ok(config)
}

#[tauri::command]
async fn set_config_value(app_handle: AppHandle, key: &str, value: &str) -> Result<(), String> {
    sql::set_config_value(key, value)?;
    if key == "screenshot_delay"
        || key == "user_intention_delay"
        || key == "enable_background_tasks"
    {
        background_tasks::manage_background_tasks(app_handle.clone()).await?;
    }
    app_handle
        .emit("set-config-value", ())
        .map_err(|e| format!("Failed to emit set-config-value event: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn add_mcp_server(
    app_handle: AppHandle,
    name: String,
    command: String,
    args: Vec<String>,
    envs: Option<HashMap<String, String>>,
) -> Result<(), String> {
    let mut config = McpServerConfig::new(name, command, args);

    if let Some(envs) = envs {
        config = config.with_envs(envs);
    }

    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager
        .add_server(config)
        .await
        .map_err(|e| format!("Failed to add MCP server: {}", e))
}

#[tauri::command]
async fn remove_mcp_server(app_handle: AppHandle, name: String) -> Result<(), String> {
    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager
        .remove_server(&name)
        .await
        .map_err(|e| format!("Failed to remove MCP server '{}': {}", name, e))
}

#[tauri::command]
async fn list_mcp_servers(app_handle: AppHandle) -> Result<Vec<String>, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    Ok(mcp_manager.list_servers().await)
}

#[tauri::command]
async fn is_mcp_server_running(app_handle: AppHandle, name: String) -> Result<bool, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    Ok(mcp_manager.is_server_running(&name).await)
}

#[tauri::command]
async fn get_mcp_server_config(
    app_handle: AppHandle,
    name: String,
) -> Result<Option<McpServerConfig>, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    Ok(mcp_manager.get_server_config(&name).await)
}

#[tauri::command]
async fn list_mcp_tools(
    app_handle: AppHandle,
    server_name: String,
) -> Result<Vec<rmcp::model::Tool>, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager
        .list_tools(&server_name)
        .await
        .map_err(|e| format!("Failed to list tools for server '{}': {}", server_name, e))
}

#[tauri::command]
async fn get_all_mcp_tools(
    app_handle: AppHandle,
) -> Result<HashMap<String, Vec<rmcp::model::Tool>>, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager
        .get_all_tools()
        .await
        .map_err(|e| format!("Failed to get all MCP tools: {}", e))
}

#[tauri::command]
async fn call_mcp_tool(
    app_handle: AppHandle,
    tool_name: String,
    arguments: Option<serde_json::Map<String, serde_json::Value>>,
) -> Result<rmcp::model::CallToolResult, String> {
    let mcp_manager = app_handle.state::<McpManager>();
    mcp_manager
        .call_tool(&tool_name, arguments)
        .await
        .map_err(|e| format!("Failed to call tool '{}': {}", tool_name, e))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Err(e) = sql::init(app) {
                eprintln!("Failed to initialize database: {}", e);
                std::process::exit(1);
            }
            sql::delete_windows_info_older_than(3600).ok(); // Clear all info older than 1 hour

            // Initialize bandit agent
            if let Err(e) = contextual_bandit::manager::initialize_bandit_agent() {
                eprintln!("Failed to initialize bandit agent: {}", e);
            }

            // Initialize MCP manager with filesystem server
            let app_handle = app.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let mcp_manager = app_handle.state::<McpManager>();
                let config = McpServerConfig::new(
                    "filesystem".to_string(),
                    "npx".to_string(),
                    vec![
                        "-y".to_string(),
                        "@modelcontextprotocol/server-filesystem".to_string(),
                        ".".to_string(),
                    ],
                );

                if let Err(e) = mcp_manager.add_server(config).await {
                    eprintln!("Failed to initialize filesystem MCP server: {}", e);
                }
            });

            Ok(())
        })
        .manage(EmbeddingManager::new())
        .manage(McpManager::new())
        .invoke_handler(tauri::generate_handler![
            create_avatar_window,
            create_main_window,
            close_app,
            resize_avatar_window,
            add_app_info,
            // LLM chat
            llm::chat::call_model,
            llm::chat::stop_model,
            llm::image_analysis::take_screenshot,
            llm::user_intention::analyze_user_intention_command,
            // Embedding service
            embedding::init_embedding_service,
            embedding::embedding_service_info,
            embedding::create_embedding,
            embedding::compute_text_similarity,
            embedding::compute_embedding_similarity,
            // window_manager
            window_manager::get_active_window_info,
            // sql
            get_global_config,
            set_config_value,
            // getters
            llm::user_intention::get_user_intentions_command,
            // background tasks
            background_tasks::init_background_task_manager,
            background_tasks::stop_all_background_tasks,
            background_tasks::manage_background_tasks,
            background_tasks::get_background_tasks_status,
            // contextual bandit
            cb_manager::get_choosen_arm_from_user_intention_id,
            cb_manager::get_bandit_stats,
            cb_manager::restart_contextual_bandit,
            notifications::send_notification,
            notifications::handle_notification_response,
            // MCP
            add_mcp_server,
            remove_mcp_server,
            list_mcp_servers,
            is_mcp_server_running,
            get_mcp_server_config,
            list_mcp_tools,
            get_all_mcp_tools,
            call_mcp_tool,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
