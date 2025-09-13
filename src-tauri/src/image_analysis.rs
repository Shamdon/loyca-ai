use crate::sql::sql_types::WindowInfoData;
use crate::types::{ApiResponse, Content, ImageUrl, LLMRequest, Message};
use crate::{prompts, sql, utils};
use tauri::AppHandle;

pub async fn analyze_image(app_handle: &AppHandle) -> Result<(String, WindowInfoData), String> {
    let global_config = sql::get_config()?;

    // TODO: This function could get the pid directly and immediately compare the screenshots
    let two_latest_window_info = sql::get_latest_n_window_info_with_screenshots(2)?;

    if two_latest_window_info.len() > 1 {
        let latest_window_info = &two_latest_window_info[0];
        let previous_window_info = &two_latest_window_info[1];

        if latest_window_info.app_pid == previous_window_info.app_pid {
            if let (Some(screenshot_url), Some(previous_screenshot_url)) = (
                latest_window_info.screenshot_url.clone(),
                previous_window_info.screenshot_url.clone(),
            ) {
                // RMS similarity over RGB
                // If both images are not of the same size, this throws an error
                let similarity = utils::image_similarity(&screenshot_url, &previous_screenshot_url)
                    .unwrap_or(0.0);

                if similarity > 0.85 {
                    let window_infos = sql::get_window_info_by_pid(latest_window_info.app_pid)?;

                    let last_with_description: Vec<_> = window_infos
                        .into_iter()
                        .filter(|info| info.llm_description.is_some())
                        .rev()
                        .take(1)
                        .collect();

                    if !last_with_description.is_empty() {
                        let last_window_info_with_description = last_with_description[0].clone();

                        let time_difference = (latest_window_info.created_at
                            - last_window_info_with_description.created_at)
                            .as_seconds_f32();

                        // if is similar and has passed less than 30 seconds, avoid reprocessing
                        if time_difference < 30.0 {
                            let old_response = format!(
                                "<description>{}</description>\n<keywords>{}</keywords>\n<category>{}</category>",
                                last_window_info_with_description.llm_description.unwrap_or_default(),
                                last_window_info_with_description.llm_keywords.unwrap_or_default(),
                                last_window_info_with_description.llm_category.unwrap_or_default(),
                            );

                            #[cfg(debug_assertions)]
                            println!(
                                "Debug: Avoiding reprocessing (similarity: {}, {:.2} seconds)",
                                similarity, time_difference
                            );

                            return Ok((old_response, latest_window_info.clone()));
                        }
                    }
                }
            } else {
                return Err("Analyze image: Failed to retrieve screenshot URLs".to_string());
            };
        }
    }

    let window_info = two_latest_window_info[0].clone();
    let mut messages = prompts::get_few_shot_messages(app_handle)?;

    let mut formated_prompt = format!(
        "This application whose process name is \"{}\" has the following title: \"{}\"",
        window_info.process_name, window_info.title
    );
    formated_prompt.push_str(
        " Extract keywords. Don't forget to use <description>, <keywords>, and <category> tags separately.",
    );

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
        Ok((choice.message.content.clone(), window_info))
    } else {
        Err("No response content received from API".to_string())
    }
}
