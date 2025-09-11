use chrono;
use futures_util::StreamExt;
use reqwest;
use screenshots::Screen;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio_util::sync::CancellationToken;
use transformer_js::ClassificationManager;

mod constants;
mod image_analysis;
mod prompts;
mod sql;
mod transformer_js;
mod types;
mod utils;
mod window_manager;
use types::*;

// Global cancellation token for stopping model calls
static CANCELLATION_TOKEN: Mutex<Option<CancellationToken>> = Mutex::new(None);

#[tauri::command]
async fn get_window_info() -> Result<String, String> {
    let window_info = window_manager::get_active_window_info()
        .map_err(|e| format!("Failed to get active window info: {}", e))?;

    match sql::add_window_info(sql::sql_types::WindowInfoData {
        title: window_info.title,
        process_name: window_info.process_name,
        app_pid: window_info.pid,
        screenshot_url: None,
        focus_time: 0,
        llm_description: None,
        llm_keywords: None,
        clf_label: None,
        clf_confidence: None,
        created_at: chrono::Utc::now(),
    }) {
        Ok(id) => {
            #[cfg(debug_assertions)]
            println!("Added window info with ID: {}", id);
            Ok(id.to_string())
        }

        Err(e) => {
            #[cfg(debug_assertions)]
            println!("Failed to add window info: {}", e);

            return Err(format!("Failed to add window info: {}", e));
        }
    }
}

#[tauri::command]
async fn take_screenshot(
    app_handle: AppHandle,
    screen_type: String,
) -> Result<(String, i64), String> {
    #[cfg(target_os = "linux")]
    let _guard = window_manager::linux::ScreenshotGuard::new()
        .map_err(|e| format!("Failed to activate screenshot guard: {}", e))?;

    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;

    if screens.is_empty() {
        return Err("No screens found".to_string());
    }

    let (image, window_info_opt) = match screen_type.as_str() {
        "fullscreen" => {
            let screen = &screens[0]; // Use primary screen
            let image = screen
                .capture()
                .map_err(|e| format!("Failed to capture screen: {}", e))?;
            (image, None)
        }
        "window" => {
            // Capture the active window
            let image = window_manager::capture_active_window()
                .map_err(|e| format!("Failed to capture active window: {}", e))?;
            let window_info = window_manager::get_active_window_info()
                .map_err(|e| format!("Failed to get active window info: {}", e))?;
            (image, Some(window_info))
        }
        _ => return Err("Invalid screen type. Use 'fullscreen' or 'window'".to_string()),
    };

    let data_url = utils::image_to_url(image)?;
    let mut image_id: i64 = -1;

    if let Some(window_info) = window_info_opt {
        match sql::add_window_info(sql::sql_types::WindowInfoData {
            title: window_info.title.clone(),
            process_name: window_info.process_name.clone(),
            app_pid: window_info.pid,
            screenshot_url: Some(data_url.clone()),
            focus_time: 0,
            llm_description: None,
            llm_keywords: None,
            clf_label: None,
            clf_confidence: None,
            created_at: chrono::Utc::now(),
        }) {
            Ok(id) => {
                image_id = id;
                #[cfg(debug_assertions)]
                println!("Analyzing image...");

                let classification_manager =
                    app_handle.state::<ClassificationManager>().inner().clone();

                let data_url_clone = data_url.clone();
                let is_loyca: bool = window_info.process_name.contains("loyca");

                // Spawn the analysis in the background
                tokio::spawn(async move {
                    let response = image_analysis::analyze_image(&app_handle).await;

                    match response {
                        Ok((llm_response, latest_window_info)) => {
                            #[cfg(debug_assertions)]
                            println!("LLM response: {}", llm_response);

                            if let (Some(description), Some(keywords)) = (
                                utils::extract_xml_tag_content(&llm_response, "description"),
                                utils::extract_xml_tag_content(&llm_response, "keywords"),
                            ) {
                                #[cfg(debug_assertions)]
                                println!(
                                    "Prev clf: {} ({})",
                                    latest_window_info
                                        .clf_label
                                        .unwrap_or("Unknown".to_string()),
                                    latest_window_info.clf_confidence.unwrap_or(0.0)
                                );

                                let labels = constants::WINDOW_LABELS
                                    .iter()
                                    .map(|s| s.to_string())
                                    .collect();
                                match classification_manager
                                    .request_and_wait(
                                        &app_handle,
                                        description.clone(),
                                        labels,
                                        is_loyca,
                                    )
                                    .await
                                {
                                    Ok(result) => {
                                        // Now you have the classification result
                                        let best_label = &result.labels[result.index];
                                        let best_score = result.scores[result.index];

                                        #[cfg(debug_assertions)]
                                        println!(
                                            "Window classified as: {} (score: {})",
                                            best_label, best_score
                                        );

                                        let payload = serde_json::json!({
                                            "description": description,
                                            "keywords": keywords,
                                            "label": best_label,
                                            "score": best_score,
                                            "imagePreview": &data_url_clone,
                                            "error": ""
                                        });
                                        app_handle
                                            .emit("llm-response", payload)
                                            .map_err(|e| {
                                                format!("Failed to emit cancellation event: {}", e)
                                            })
                                            .unwrap();

                                        let _ = sql::update_llm_window_info(
                                            id,
                                            &description,
                                            &keywords,
                                            &best_label,
                                            best_score,
                                        );
                                    }
                                    Err(e) => {
                                        #[cfg(debug_assertions)]
                                        println!("Classification failed: {}", e);
                                        let _ = sql::update_llm_window_info(
                                            id,
                                            &description,
                                            &keywords,
                                            "",
                                            0.0,
                                        );
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            #[cfg(debug_assertions)]
                            println!("LLM error: {}", e);

                            let payload = serde_json::json!({
                                "description": "",
                                "keywords": "",
                                "label": "",
                                "score": 0.0,
                                "imagePreview": &data_url_clone,
                                "error": format!("{}", e)
                            });

                            app_handle
                                .emit("llm-response", payload)
                                .map_err(|e| format!("Failed to emit cancellation event: {}", e))
                                .unwrap();
                        }
                    }
                });
            }

            Err(e) => {
                #[cfg(debug_assertions)]
                println!("Failed to add window info: {}", e);

                return Err(format!("Failed to add window info: {}", e));
            }
        }
    }

    Ok((data_url, image_id))
}

#[tauri::command]
async fn stop_model() -> Result<(), String> {
    let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
    if let Some(token) = global_token.take() {
        token.cancel();
        Ok(())
    } else {
        Err("No active model call to stop".to_string())
    }
}

#[tauri::command]
async fn call_model(
    app_handle: AppHandle,
    prompt: String,
    stream: Option<bool>,
) -> Result<String, String> {
    // Create new cancellation token for this request
    let token = CancellationToken::new();

    // Store the token globally so it can be cancelled
    {
        let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
        *global_token = Some(token.clone());
    }
    let system_prompt =
        r#"You are a helpful assistant that helps people find information."#.to_string();

    let global_config = sql::get_config()?;

    let messages = vec![
        Message {
            role: "system".to_string(),
            content: vec![Content {
                content_type: "text".to_string(),
                text: Some(system_prompt),
                image_url: None,
            }],
        },
        Message {
            role: "user".to_string(),
            content: vec![Content {
                content_type: "text".to_string(),
                text: Some(prompt),
                image_url: None,
            }],
        },
    ];

    // Prepare the request
    let with_stream = stream.unwrap_or(true);
    let request_body = LLMRequest {
        stream: Some(with_stream),
        model: Some(global_config.model),
        messages: messages,
    };

    // Make the API call
    let client = reqwest::Client::new();
    let mut full_url = global_config.base_url;
    full_url.push_str("/v1/chat/completions");
    let response = client
        .post(full_url)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", global_config.api_key))
        .json(&request_body)
        .send()
        .await
        .map_err(|e| format!("Failed to send request: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let error_text = response.text().await.unwrap_or_default();
        return Err(format!(
            "API request failed with status {}: {}",
            status, error_text
        ));
    }

    if with_stream {
        let mut stream_response = response.bytes_stream();
        let mut buffer = String::new();

        loop {
            tokio::select! {
                // Check for cancellation
                _ = token.cancelled() => {
                    // Clear the global token since we're done
                    {
                        let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
                        *global_token = None;
                    }
                    app_handle
                        .emit("call-cancelled", ())
                        .map_err(|e| format!("Failed to emit cancellation event: {}", e))?;
                    return Ok("Stream cancelled.".to_string());
                }
                // Process stream chunks
                chunk_result = stream_response.next() => {
                    let Some(chunk_result) = chunk_result else {
                        break;
                    };
                    let chunk = chunk_result.map_err(|e| format!("Failed to read stream chunk: {}", e))?;
                    buffer.push_str(&String::from_utf8_lossy(&chunk));

                    while let Some(newline_pos) = buffer.find('\n') {
                        let line: String = buffer.drain(..=newline_pos).collect();

                        let trimmed_line = line.trim();
                        if !trimmed_line.starts_with("data: ") {
                            continue;
                        }

                        let data = &trimmed_line[6..]; // Remove the "data: " prefix

                        if data == "[DONE]" {
                            // Clear the global token since we're done
                            {
                                let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
                                *global_token = None;
                            }
                            app_handle
                                .emit("call-complete", ())
                                .map_err(|e| format!("Failed to emit completion event: {}", e))?;
                            return Ok("Stream completed.".to_string());
                        }

                        // Attempt to parse the JSON data from the line.
                        match serde_json::from_str::<StreamChunk>(data) {
                            Ok(chunk_data) => {
                                if let Some(choice) = chunk_data.choices.first() {
                                    if let Some(content) = &choice.delta.content {
                                        // Emit the content piece to the frontend.
                                        app_handle
                                            .emit("call-chunk", content.clone())
                                            .map_err(|e| format!("Failed to emit chunk event: {}", e))?;
                                    }
                                }
                            }
                            Err(e) => {
                                // Log parsing errors but don't crash. Some lines might be malformed.
                                eprintln!("Failed to parse stream JSON chunk: {}, data: '{}'", e, data);
                            }
                        }
                    }
                }
            }
        }

        // If the loop finishes without receiving "[DONE]", we still signal completion.
        // Clear the global token since we're done
        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = None;
        }
        app_handle
            .emit("call-complete", ())
            .map_err(|e| format!("Failed to emit final completion event: {}", e))?;
        Ok("Stream finished.".to_string())
    } else {
        // --- Handle Non-Streaming Response ---
        let api_response: ApiResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse non-streaming response: {}", e))?;

        // Clear the global token since we're done
        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = None;
        }

        if let Some(choice) = api_response.choices.first() {
            Ok(choice.message.content.clone())
        } else {
            Err("No response content received from API".to_string())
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
    app_handle
        .emit("set-config-value", ())
        .map_err(|e| format!("Failed to emit set-config-value event: {}", e))?;
    Ok(())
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
            sql::delete_windows_info_older_than(0).ok(); // Clear all
            Ok(())
        })
        .manage(ClassificationManager::new())
        .invoke_handler(tauri::generate_handler![
            call_model,
            stop_model,
            get_window_info,
            take_screenshot,
            create_avatar_window,
            create_main_window,
            close_app,
            resize_avatar_window,
            // Transformer.js (Handled by frontend)
            transformer_js::zero_shot_classification,
            // window_manager
            window_manager::get_active_window_info,
            // sql
            get_global_config,
            set_config_value
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
