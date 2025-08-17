use base64::{engine::general_purpose, Engine as _};
use chrono;
use image::ImageFormat;
use reqwest;
use screenshots::Screen;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[derive(Serialize, Deserialize)]
struct ImageAnalysisRequest {
    model: Option<String>,
    messages: Vec<Message>,
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: String,
    content: Vec<Content>,
}

#[derive(Serialize, Deserialize)]
struct Content {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_url: Option<ImageUrl>,
}

#[derive(Serialize, Deserialize)]
struct ImageUrl {
    url: String,
}

#[derive(Serialize, Deserialize)]
struct ApiResponse {
    choices: Vec<Choice>,
}

#[derive(Serialize, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Serialize, Deserialize)]
struct ResponseMessage {
    content: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct ChatMessage {
    message: String,
    timestamp: String,
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
async fn take_screenshot(screen_type: String) -> Result<String, String> {
    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;

    if screens.is_empty() {
        return Err("No screens found".to_string());
    }

    let screen = &screens[0]; // Use primary screen for now

    let image = match screen_type.as_str() {
        "fullscreen" => screen
            .capture()
            .map_err(|e| format!("Failed to capture screen: {}", e))?,
        "window" => {
            // For now, capture fullscreen as well - window-specific capture would need additional libraries
            // In a future enhancement, we could use platform-specific APIs to get the focused window
            screen
                .capture()
                .map_err(|e| format!("Failed to capture screen: {}", e))?
        }
        _ => return Err("Invalid screen type. Use 'fullscreen' or 'window'".to_string()),
    };

    // Convert to base64
    let mut buffer = Vec::new();
    let mut cursor = Cursor::new(&mut buffer);

    // The capture() method already returns an RgbaImage
    // Convert the screenshots image to the image crate format
    let width = image.width();
    let height = image.height();
    let raw_data = image.into_raw();
    let image_buffer =
        image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_data)
            .ok_or_else(|| "Failed to create image buffer".to_string())?;
    let dynamic_image = image::DynamicImage::ImageRgba8(image_buffer);

    dynamic_image
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode image: {}", e))?;

    let base64_image = general_purpose::STANDARD.encode(&buffer);
    let data_url = format!("data:image/png;base64,{}", base64_image);

    Ok(data_url)
}

#[tauri::command]
async fn analyze_screenshot(
    screenshot_data: String,
    api_key: String,
    model: Option<String>,
    prompt: Option<String>,
) -> Result<String, String> {
    // Prepare the request with the screenshot data URL
    let request_body = ImageAnalysisRequest {
        model: Some(model.unwrap_or("baidu/ernie-4.5-vl-28b-a3b".to_string())),
        messages: vec![Message {
            role: "user".to_string(),
            content: vec![
                Content {
                    content_type: "text".to_string(),
                    text: Some(prompt.unwrap_or("What is in this screenshot?".to_string())),
                    image_url: None,
                },
                Content {
                    content_type: "image_url".to_string(),
                    text: None,
                    image_url: Some(ImageUrl {
                        url: screenshot_data,
                    }),
                },
            ],
        }],
    };

    // Make the API call
    let client = reqwest::Client::new();
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", api_key))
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
async fn setup_shortcuts(app_handle: AppHandle) -> Result<(), String> {
    let global_shortcut = app_handle.global_shortcut();

    // Register shortcuts (without callbacks - events will be handled elsewhere)
    global_shortcut
        .register("CommandOrControl+Shift+F")
        .map_err(|e| format!("Failed to register fullscreen shortcut: {}", e))?;

    global_shortcut
        .register("CommandOrControl+Shift+W")
        .map_err(|e| format!("Failed to register window shortcut: {}", e))?;

    Ok(())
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
    let chat_message = ChatMessage { message, timestamp };

    app_handle
        .emit("chat-message", &chat_message)
        .map_err(|e| format!("Failed to emit message to avatar window: {}", e))?;

    Ok(())
}

#[tauri::command]
async fn analyze_image(
    image_path: String,
    api_key: String,
    model: Option<String>,
    prompt: Option<String>,
) -> Result<String, String> {
    // Read the image file
    let image_data =
        fs::read(&image_path).map_err(|e| format!("Failed to read image file: {}", e))?;

    // Convert to base64
    let base64_image = general_purpose::STANDARD.encode(&image_data);

    // Determine the image format based on file extension
    let extension = Path::new(&image_path)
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
    let data_url = format!("data:{};base64,{}", mime_type, base64_image);

    // Prepare the request
    let request_body = ImageAnalysisRequest {
        model: Some(model.unwrap_or("baidu/ernie-4.5-vl-28b-a3b".to_string())),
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
    let response = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", api_key))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            greet,
            analyze_image,
            take_screenshot,
            analyze_screenshot,
            setup_shortcuts,
            create_avatar_window,
            send_message_to_avatar,
            resize_avatar_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
