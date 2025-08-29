use crate::types::{ApiResponse, Content, ImageUrl, LLMRequest, Message};
use crate::{prompts, sql};

pub async fn analyze_image(image_id: i64, prompt: Option<String>) -> Result<String, String> {
    let mut messages = prompts::get_few_shot_messages()?;

    let mut formated_prompt = prompt.unwrap_or("What is the user trying to do?".to_string());
    formated_prompt.push_str(" Don't forget to use <think> and <intention> tags separately.");

    let global_config = sql::get_config()?;
    let window_info = sql::get_window_info_by_id(image_id)?;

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
