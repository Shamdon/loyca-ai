use crate::constants::{SIMILARITY_THRESHOLD, TIME_DIFFERENCE_THRESHOLD};
use crate::sql::sql_types::WindowInfoData;
use crate::types::{ApiResponse, Content, ImageUrl, LLMRequest, Message};
use crate::{prompts, sql, utils};
use once_cell::sync::Lazy;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

static ANALYSIS_IN_PROGRESS: Lazy<Arc<Mutex<bool>>> = Lazy::new(|| Arc::new(Mutex::new(false)));

pub async fn analyze_image(
    app_handle: &AppHandle,
    window_info: &WindowInfoData,
) -> Result<String, String> {
    // Check if analysis is already in progress
    {
        let mut is_analyzing = ANALYSIS_IN_PROGRESS.lock().unwrap();
        if *is_analyzing {
            return Err("Image analysis already in progress".to_string());
        }
        *is_analyzing = true;
    }

    // Ensure we reset the flag when function exits, regardless of success or failure
    let _guard = AnalysisGuard;
    let global_config = sql::get_config()?;

    let latest_window_info = sql::get_window_info_by_pid(window_info.app_pid, 1)?;
    let mut previous_description: Option<String> = None;

    if latest_window_info.len() == 1 {
        let latest_window_info = &latest_window_info[0];

        if latest_window_info.app_pid == window_info.app_pid {
            // Check if title and PID match for context enhancement
            if latest_window_info.title == window_info.title
                && latest_window_info.process_name == window_info.process_name
            {
                previous_description = latest_window_info.llm_description.clone();
            }

            if let (Some(screenshot_url), Some(previous_screenshot_url)) = (
                latest_window_info.screenshot_url.clone(),
                window_info.screenshot_url.clone(),
            ) {
                // RMS similarity over RGB
                // If both images are not of the same size, this throws an error
                let similarity = utils::image_similarity(&screenshot_url, &previous_screenshot_url)
                    .unwrap_or(0.0);

                if similarity > SIMILARITY_THRESHOLD {
                    let time_difference =
                        (window_info.created_at - latest_window_info.created_at).as_seconds_f32();

                    // if is similar and has passed less than threshold, avoid reprocessing
                    if time_difference < TIME_DIFFERENCE_THRESHOLD {
                        return Err(format!(
                            "Avoiding reprocessing (similarity: {}, {:.2} seconds)",
                            similarity, time_difference
                        ));
                    }
                }
            } else {
                return Err("Analyze image: Failed to retrieve screenshot URLs".to_string());
            };
        }
    }

    let mut messages = prompts::get_few_shot_messages(app_handle)?;

    let mut formated_prompt = format!(
        "This application whose process name is \"{}\" has the following title: \"{}\"",
        window_info.process_name, window_info.title
    );

    formated_prompt.push_str(
        " Extract keywords. Don't forget to use <description>, <keywords>, and <category> tags separately.",
    );

    // Add previous description context if available
    if let Some(prev_desc) = previous_description {
        formated_prompt.push_str(&format!(
            "\n\nPrevious analysis of this same application: {}",
            prev_desc
        ));
    }
    match &window_info.screenshot_url {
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
                        image_url: Some(ImageUrl { url: path.clone() }),
                    },
                ],
            });
        }
        None => {
            return Err("No screenshot path found".to_string());
        }
    }

    let request_body = LLMRequest {
        stream: Some(false),
        model: Some(global_config.model),
        messages: messages,
    };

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

// Guard struct to ensure the analysis flag is reset when the function exits
struct AnalysisGuard;

impl Drop for AnalysisGuard {
    fn drop(&mut self) {
        let mut is_analyzing = ANALYSIS_IN_PROGRESS.lock().unwrap();
        *is_analyzing = false;
    }
}
