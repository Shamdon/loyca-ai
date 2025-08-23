use base64::{engine::general_purpose, Engine as _};
use chrono;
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

    Ok(data_url)
}

#[tauri::command]
async fn analyze_image(
    image_input: String,
    url: Option<String>,
    api_key: Option<String>,
    model: Option<String>,
    prompt: Option<String>,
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
    let request_body = ImageAnalysisRequest {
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
    let mut full_url = url.unwrap_or("https://openrouter.ai/api".to_string());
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
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    if let Some(choice) = api_response.choices.first() {
        Ok(choice.message.content.clone())
    } else {
        Err("No response content received from API".to_string())
    }
}

#[tauri::command]
async fn create_avatar_window(app_handle: AppHandle) -> Result<(), String> {
    WebviewWindowBuilder::new(&app_handle, "avatar", WebviewUrl::App("avatar.html".into()))
        .title("Avatar")
        .inner_size(120.0, 120.0)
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
