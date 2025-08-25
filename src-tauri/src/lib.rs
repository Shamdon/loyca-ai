use chrono;
use futures_util::StreamExt;
use reqwest;
use screenshots::Screen;
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindowBuilder};

mod constants;
mod prompts;
mod sql;
mod types;
mod utils;
mod window_manager;
use types::*;

#[tauri::command]
async fn take_screenshot(screen_type: String) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let _guard = window_manager::linux::ScreenshotGuard::new()
        .map_err(|e| format!("Failed to activate screenshot guard: {}", e))?;

    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;

    if screens.is_empty() {
        return Err("No screens found".to_string());
    }

    let image = match screen_type.as_str() {
        "fullscreen" => {
            let screen = &screens[0]; // Use primary screen
            screen
                .capture()
                .map_err(|e| format!("Failed to capture screen: {}", e))?
        }
        "window" => {
            // Capture the active window
            window_manager::capture_active_window()
                .map_err(|e| format!("Failed to capture active window: {}", e))?
        }
        _ => return Err("Invalid screen type. Use 'fullscreen' or 'window'".to_string()),
    };

    let data_url = utils::image_to_url(image)?;

    if screen_type.as_str() == "window" {
        let window_info = window_manager::get_active_window_info()
            .map_err(|e| format!("Failed to get active window info: {}", e))?;

        match sql::add_window_info(sql::sql_types::WindowInfoData {
            title: window_info.title,
            process_name: window_info.process_name,
            pid: window_info.pid,
            screenshot_path: Some(data_url.clone()),
            llm_summary: None,
            created_at: chrono::Utc::now(),
        }) {
            Ok(_) => (),
            Err(e) => return Err(format!("Failed to add window info: {}", e)),
        }
    }

    Ok(data_url)
}

#[tauri::command]
async fn analyze_image(
    image_id: i64,
    url: Option<String>,
    api_key: Option<String>,
    model: Option<String>,
    prompt: Option<String>,
) -> Result<(), String> {
    let mut messages = prompts::get_few_shot_messages()?;

    let mut formated_prompt = prompt.unwrap_or("What is the user trying to do?".to_string());
    formated_prompt.push_str(" Don't forget to use <think> and <intention> tags separately.");

    let window_info = sql::get_window_info(image_id)?;

    match window_info.screenshot_path {
        Some(path) => {
            messages.push(Message {
                role: "user".to_string(),
                content: vec![
                    Content {
                        content_type: "text".to_string(),
                        text: Some(formated_prompt),
                        image_url: None,
                    },
                    Content {
                        content_type: "image_url".to_string(),
                        text: None,
                        image_url: Some(ImageUrl { url: path }),
                    },
                ],
            });
        }
        None => {
            return Err("No screenshot path found".to_string());
        }
    }

    // Prepare the request
    let request_body = LLMRequest {
        stream: Some(false),
        model: Some(model.unwrap_or(constants::MODEL_NAME.to_string())),
        messages: messages,
    };

    // Make the API call
    let client = reqwest::Client::new();
    let mut full_url = url.unwrap_or_else(|| constants::API_URL.to_string());
    full_url.push_str("/v1/chat/completions");
    let response = client
        .post(full_url)
        .header("Content-Type", "application/json")
        .header(
            "Authorization",
            format!("Bearer {}", api_key.unwrap_or_default()),
        )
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

    let api_response: ApiResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse non-streaming response: {}", e))?;

    if let Some(choice) = api_response.choices.first() {
        if let Some(user_intention) =
            utils::extract_xml_tag_content(&choice.message.content, "intention")
        {
            let _ = sql::update_llm_summary(image_id, &user_intention);
        }
        Ok(())
    } else {
        Err("No response content received from API".to_string())
    }
}

#[tauri::command]
async fn call_model(
    app_handle: AppHandle,
    prompt: String,
    url: Option<String>,
    api_key: Option<String>,
    model: Option<String>,
    stream: Option<bool>,
) -> Result<String, String> {
    let system_prompt =
        r#"You are a helpful assistant that helps people find information."#.to_string();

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
        model: Some(model.unwrap_or(constants::MODEL_NAME.to_string())),
        messages: messages,
    };

    // Make the API call
    let client = reqwest::Client::new();
    let mut full_url = url.unwrap_or_else(|| constants::API_URL.to_string());
    full_url.push_str("/v1/chat/completions");
    let response = client
        .post(full_url)
        .header("Content-Type", "application/json")
        .header(
            "Authorization",
            format!("Bearer {}", api_key.unwrap_or_default()),
        )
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

        while let Some(chunk_result) = stream_response.next().await {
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
                    app_handle
                        .emit("analysis-complete", ())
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
                                    .emit("analysis-chunk", content.clone())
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

        // If the loop finishes without receiving "[DONE]", we still signal completion.
        app_handle
            .emit("analysis-complete", ())
            .map_err(|e| format!("Failed to emit final completion event: {}", e))?;
        Ok("Stream finished.".to_string())
    } else {
        // --- Handle Non-Streaming Response ---
        let api_response: ApiResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse non-streaming response: {}", e))?;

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
    let avatar_height = 120.0;
    let margin = 20.0;

    // bottom right corner
    let x_position = screen.display_info.width as f64 - avatar_width - margin;
    let y_position = screen.display_info.height as f64 - avatar_height - margin;

    WebviewWindowBuilder::new(&app_handle, "avatar", WebviewUrl::App("avatar.html".into()))
        .title("Avatar")
        .inner_size(avatar_width, avatar_height)
        .position(x_position, y_position)
        // .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .transparent(true)
        .build()
        .map_err(|e| format!("Failed to create avatar window: {}", e))?;
    Ok(())
}

#[tauri::command]
fn resize_avatar_window(width: f64, height: f64, window: tauri::Window) -> Result<(), String> {
    let scale_factor = window.scale_factor().map_err(|e| e.to_string())?;

    // Get the window's current size and position with explicit type annotations.
    let current_size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale_factor);

    let current_position = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale_factor);

    // Calculate the change in height and width.
    let delta_h = current_size.height - height;
    let delta_w = current_size.width - width;

    // Calculate the new top-left position.
    let new_position = tauri::LogicalPosition {
        x: current_position.x + (delta_w / 2.0),
        y: current_position.y + delta_h,
    };

    // Define the new size.
    let new_size = tauri::LogicalSize { width, height };

    // Apply the new size AND the new position.
    window.set_size(new_size).map_err(|e| e.to_string())?;
    window
        .set_position(new_position)
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
async fn send_message_to_avatar(app_handle: AppHandle, message: String) -> Result<(), String> {
    let timestamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let chat_message = AvatarChatMessage { message, timestamp };

    app_handle
        .emit("chat-message", &chat_message)
        .map_err(|e| format!("Failed to emit message to avatar window: {}", e))?;

    Ok(())
}

#[tauri::command]
async fn get_active_window_info() -> Result<WindowInfo, String> {
    window_manager::get_active_window_info()
        .map_err(|e| format!("Failed to get active window info: {}", e))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Err(e) = sql::init(app) {
                eprintln!("Failed to initialize database: {}", e);
                std::process::exit(1);
            }
            sql::delete_windows_info_older_than(0).ok(); // Clear all
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            analyze_image,
            call_model,
            take_screenshot,
            create_avatar_window,
            send_message_to_avatar,
            resize_avatar_window,
            get_active_window_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
