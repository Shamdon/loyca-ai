use crate::types::{ApiResponse, Content, ImageUrl, LLMRequest, Message};
use crate::{prompts, sql};
use tauri::AppHandle;

pub async fn analyze_image(app_handle: &AppHandle) -> Result<String, String> {
    let global_config = sql::get_config()?;

    let two_latest_window_info = sql::get_latest_n_window_info_with_screenshots(2)?;

    let mut is_same_window = false;

    if two_latest_window_info.len() > 1 {
        let latest_window_info = &two_latest_window_info[0];
        let previous_window_info = &two_latest_window_info[1];
        is_same_window = latest_window_info.app_pid == previous_window_info.app_pid;
    }

    let window_info = two_latest_window_info[0].clone();

    let mut messages = if is_same_window {
        #[cfg(debug_assertions)]
        println!("Debug: Same window detected - using history instead of few-shot");

        prompts::user_intention::get_few_shot_messages(app_handle)?
        // prompts::user_intention::get_history_messages(window_info.app_pid)?
    } else {
        prompts::user_intention::get_few_shot_messages(app_handle)?
    };

    let mut formated_prompt = format!(
        "This application whose process name is \"{}\" has the following title: \"{}\"",
        window_info.process_name, window_info.title
    );
    formated_prompt.push_str(" What is the user trying to do? Don't forget to use <description> and <intention> tags separately.");

    match window_info.screenshot_url {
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
