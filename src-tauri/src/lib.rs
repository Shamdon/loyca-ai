use base64::{engine::general_purpose, Engine as _};
use chrono;
use futures_util::StreamExt;
use reqwest;
use screenshots::{
    image::{DynamicImage, ImageFormat},
    Screen,
};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindowBuilder};

mod constants;
mod sql;
mod types;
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

    // Convert to base64
    let mut buffer = Vec::new();
    let mut cursor = Cursor::new(&mut buffer);

    // Convert RgbaImage to DynamicImage for encoding
    let dynamic_image = DynamicImage::ImageRgba8(image);

    dynamic_image
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode image: {}", e))?;

    let base64_image = general_purpose::STANDARD.encode(&buffer);
    let data_url = format!("data:image/png;base64,{}", base64_image);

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
    app_handle: AppHandle,
    image_input: String,
    url: Option<String>,
    api_key: Option<String>,
    model: Option<String>,
    prompt: Option<String>,
    stream: Option<bool>,
) -> Result<String, String> {
    // Check if input is already a data URL or a file path
    let data_url = if image_input.starts_with("data:") {
        // Already a data URL (e.g., from screenshot)
        image_input
    } else {
        // File path - read and convert to data URL
        let image_data =
            fs::read(&image_input).map_err(|e| format!("Failed to read image file: {}", e))?;

        // Convert to base64
        let base64_image = general_purpose::STANDARD.encode(&image_data);

        // Determine the image format based on file extension
        let extension = Path::new(&image_input)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("png")
            .to_lowercase();

        let mime_type = match extension.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => "image/png", // default fallback
        };

        // Create the data URL
        format!("data:{};base64,{}", mime_type, base64_image)
    };

    // Prepare the request
    let with_stream = stream.unwrap_or(true);
    let request_body = ImageAnalysisRequest {
        stream: Some(with_stream),
        model: Some(model.unwrap_or(constants::MODEL_NAME.to_string())),
        messages: vec![Message {
            role: "user".to_string(),
            content: vec![
                Content {
                    content_type: "text".to_string(),
                    text: Some(prompt.unwrap_or("What is in this image?".to_string())),
                    image_url: None,
                },
                Content {
                    content_type: "image_url".to_string(),
                    text: None,
                    image_url: Some(ImageUrl { url: data_url }),
                },
            ],
        }],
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
        // --- 4a. Handle Streaming Response ---
        let mut stream_response = response.bytes_stream();
        let mut buffer = String::new();

        while let Some(chunk_result) = stream_response.next().await {
            let chunk = chunk_result.map_err(|e| format!("Failed to read stream chunk: {}", e))?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));

            // Process all complete lines (events) in the buffer.
            // An event is terminated by a newline character.
            while let Some(newline_pos) = buffer.find('\n') {
                // Extract the line and remove it from the buffer.
                // Using drain is more efficient than creating a new string.
                let line: String = buffer.drain(..=newline_pos).collect();

                let trimmed_line = line.trim();
                if !trimmed_line.starts_with("data: ") {
                    continue; // Skip empty lines or comments in the stream
                }

                let data = &trimmed_line[6..]; // Remove the "data: " prefix

                if data == "[DONE]" {
                    // The API signals that the stream is complete.
                    app_handle
                        .emit("analysis-complete", ())
                        .map_err(|e| format!("Failed to emit completion event: {}", e))?;
                    // Return successfully, ending the stream processing.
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
        // --- 4b. Handle Non-Streaming Response ---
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

    let avatar_width = 120.0;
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
            take_screenshot,
            create_avatar_window,
            send_message_to_avatar,
            resize_avatar_window,
            get_active_window_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
