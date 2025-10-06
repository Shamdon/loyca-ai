use chrono::{Duration, Utc};
use contextual_bandit::{manager as cb_manager, notifications};
use embedding::service::EmbeddingManager;
use llm::mcp;
use ocr::OcrManager;
use screenshots::Screen;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::{llm::local_tools::LocalToolRegistry, sql::model::ToolData};
mod background_tasks;
mod constants;
mod contextual_bandit;
mod embedding;
mod helpers;
mod llm;
mod ocr;
mod sql;
mod window_manager;

#[tauri::command]
async fn add_app_info() -> Result<String, String> {
    let window_info = window_manager::get_active_window_info()
        .map_err(|e| format!("Failed to get active window info: {}", e))?;

    match sql::queries::add_app(
        window_info.pid,
        &window_info.process_name,
        &window_info.title,
    ) {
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
    let mcp_manager = app_handle.state::<mcp::McpManager>();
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
async fn get_global_config() -> Result<sql::model::GlobalConfig, String> {
    let config = sql::get_config()?;
    Ok(config)
}

#[tauri::command]
async fn get_window_info_by_pid(
    pid: u32,
    limit: u32,
) -> Result<Vec<sql::model::WindowInfoData>, String> {
    sql::queries::get_window_info_by_pid(pid, limit)
        .map_err(|e| format!("Failed to get window info: {}", e))
}

#[tauri::command]
async fn get_all_apps() -> Result<Vec<sql::model::AppData>, String> {
    let end_time = Utc::now();
    let start_time = end_time - Duration::days(30);
    sql::queries::get_apps_in_time_window(None, start_time, end_time)
        .map_err(|e| format!("Failed to get all apps: {}", e))
}

#[tauri::command]
async fn get_apps_by_time_range(hours: i64) -> Result<Vec<sql::model::AppData>, String> {
    let end_time = Utc::now();
    let start_time = end_time - Duration::hours(hours);
    sql::queries::get_apps_in_time_window(None, start_time, end_time)
        .map_err(|e| format!("Failed to get apps by time range: {}", e))
}

#[tauri::command]
async fn get_window_info_by_pid_and_time(
    pid: u32,
    limit: u32,
    hours: Option<i64>,
) -> Result<Vec<sql::model::WindowInfoData>, String> {
    match hours {
        Some(h) => {
            let end_time = Utc::now();
            let start_time = end_time - Duration::hours(h);
            sql::queries::get_window_info_by_pid_in_time_range(pid, limit, start_time, end_time)
                .map_err(|e| format!("Failed to get window info by time range: {}", e))
        }
        None => sql::queries::get_window_info_by_pid(pid, limit)
            .map_err(|e| format!("Failed to get window info: {}", e)),
    }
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

    if key == "enable_background_tasks" && value == "true" {
        sql::queries::delete_app_transitions().ok(); // clear all transitions
    }

    app_handle
        .emit("set-config-value", ())
        .map_err(|e| format!("Failed to emit set-config-value event: {}", e))?;
    Ok(())
}

#[tauri::command]
async fn get_local_tools() -> Result<Vec<ToolData>, String> {
    sql::queries::get_local_tools().map_err(|e| format!("Failed to get local tools: {}", e))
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
            sql::queries::delete_windows_info_older_than(3600 * 24).ok(); // Clear all info older than 1 day

            // Initialize bandit agent
            if let Err(e) = contextual_bandit::manager::initialize_bandit_agent() {
                eprintln!("Failed to initialize bandit agent: {}", e);
            }

            // Get app data directory for MCP config and initialize manager
            let app_data_dir = app.path().app_data_dir().unwrap();
            let config_path = app_data_dir.join("mcp_config.json");
            let mcp_manager = mcp::McpManager::with_config_path(config_path);

            // Store the manager in app state
            app.manage(mcp_manager.clone());

            // Initialize MCP manager and load servers from config
            tauri::async_runtime::spawn(async move {
                // Load existing servers from config file
                if let Err(e) = mcp_manager.load_servers_from_config().await {
                    eprintln!("Failed to load MCP servers from config: {}", e);
                }
            });

            // Update Local Tools
            sql::queries::update_local_tools(LocalToolRegistry::tools())?;

            Ok(())
        })
        .manage(EmbeddingManager::new())
        .manage(OcrManager::new())
        .invoke_handler(tauri::generate_handler![
            create_avatar_window,
            create_main_window,
            close_app,
            resize_avatar_window,
            add_app_info,
            get_local_tools,
            // LLM chat
            llm::chat::call_model,
            llm::chat::stop_model,
            llm::chat::validate_connection,
            llm::image_analysis::take_screenshot,
            llm::user_intention::analyze_user_intention_command,
            llm::suggestions::generate_fake_suggestion,
            llm::suggestions::screenshots_context,
            // Embedding service
            embedding::init_embedding_service,
            embedding::embedding_service_info,
            embedding::create_embedding,
            embedding::compute_text_similarity,
            embedding::compute_embedding_similarity,
            // OCR service
            ocr::init_ocr_service,
            ocr::ocr_service_info,
            ocr::process_image_from_url,
            ocr::take_screenshot_and_process,
            // window_manager
            window_manager::get_active_window_info,
            // sql
            get_global_config,
            set_config_value,
            get_window_info_by_pid,
            get_window_info_by_pid_and_time,
            get_all_apps,
            get_apps_by_time_range,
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
            mcp::add_mcp_server,
            mcp::remove_mcp_server,
            mcp::list_mcp_servers,
            mcp::is_mcp_server_running,
            mcp::get_mcp_server_config,
            mcp::list_mcp_tools,
            mcp::update_tool_status,
            mcp::update_tool_status_by_server,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
