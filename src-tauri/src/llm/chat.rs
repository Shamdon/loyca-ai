use crate::sql;
use crate::types::{ApiResponse, Content, LLMRequest, Message, StreamChunk};
use futures_util::StreamExt;
use reqwest;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

// Global cancellation token for stopping model calls
static CANCELLATION_TOKEN: Mutex<Option<CancellationToken>> = Mutex::new(None);

#[tauri::command]
pub async fn call_model(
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
pub async fn stop_model() -> Result<(), String> {
    let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
    if let Some(token) = global_token.take() {
        token.cancel();
        Ok(())
    } else {
        Err("No active model call to stop".to_string())
    }
}
