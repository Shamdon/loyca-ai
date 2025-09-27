use crate::{
    llm::model::{ApiResponse, CompletionRequest, Message, StreamChunk, Tool},
    sql::sql_types::GlobalConfig,
};
use futures_util::StreamExt;
use reqwest::{Client as HttpClient, Response as HttpResponse};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use std::sync::Mutex;

// Global cancellation token for stopping model calls
pub static CANCELLATION_TOKEN: Mutex<Option<CancellationToken>> = Mutex::new(None);

pub struct LLMClient {
    client: HttpClient,
    pub stream: bool,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    pub temperature: f32,
    pub tools: Option<Vec<Tool>>,
    pub cancellation_token: CancellationToken,
}

impl LLMClient {
    pub fn new(
        stream: bool,
        model: String,
        api_key: String,
        base_url: String,
        temperature: f32,
        tools: Option<Vec<Tool>>,
    ) -> Self {
        let cancellation_token = CancellationToken::new();
        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = Some(cancellation_token.clone());
        }
        Self {
            client: HttpClient::new(),
            stream,
            model,
            api_key,
            base_url,
            temperature,
            tools,
            cancellation_token,
        }
    }

    pub fn from_config(config: GlobalConfig, stream: bool) -> Self {
        let mut full_url = config.base_url;
        full_url.push_str("/v1/chat/completions");

        let cancellation_token = CancellationToken::new();
        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = Some(cancellation_token.clone());
        }

        Self {
            client: HttpClient::new(),
            stream,
            model: config.model,
            api_key: config.api_key,
            base_url: full_url,
            temperature: 0.0, // config.temperature,
            tools: None,
            cancellation_token,
        }
    }

    async fn complete(&self, messages: Vec<Message>) -> Result<HttpResponse, String> {
        let request_body = CompletionRequest {
            stream: self.stream,
            messages,
            model: self.model.clone(),
            temperature: self.temperature.clone(),
            tools: self.tools.clone(),
        };

        let response = self
            .client
            .post(&self.base_url)
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", self.api_key))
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

        Ok(response)
    }

    async fn handle_stream(
        &self,
        app_handle: &AppHandle,
        response: HttpResponse,
    ) -> Result<(String, bool), String> {
        let mut stream_response = response.bytes_stream();
        let mut buffer = String::new();
        let mut full_content = String::new();

        loop {
            tokio::select! {
                // Check for cancellation
                _ = self.cancellation_token.cancelled() => {
                    {
                        let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
                        *global_token = None;
                    }
                    app_handle
                        .emit("call-cancelled", ())
                        .map_err(|e| format!("Failed to emit cancellation event: {}", e))?;
                    return Ok((full_content, true));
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
                            {
                                let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
                                *global_token = None;
                            }
                            app_handle
                                .emit("call-complete", ())
                                .map_err(|e| format!("Failed to emit completion event: {}", e))?;
                            return Ok((full_content, false));
                        }

                        // Attempt to parse the JSON data from the line.
                        match serde_json::from_str::<StreamChunk>(data) {
                            Ok(chunk_data) => {
                                if let Some(choice) = chunk_data.choices.first() {
                                    if let Some(content) = &choice.delta.content {
                                        full_content.push_str(content);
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

        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = None;
        }
        app_handle
            .emit("call-complete", ())
            .map_err(|e| format!("Failed to emit final completion event: {}", e))?;
        Ok((full_content, false))
    }

    async fn handle_non_stream(response: HttpResponse) -> Result<(String, bool), String> {
        let api_response: ApiResponse = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse non-streaming response: {}", e))?;

        {
            let mut global_token = CANCELLATION_TOKEN.lock().unwrap();
            *global_token = None;
        }

        if let Some(choice) = api_response.choices.first() {
            Ok((choice.message.content.clone(), false))
        } else {
            Err("No response content received from API".to_string())
        }
    }

    pub async fn complete_and_handle(
        &self,
        app_handle: &AppHandle,
        messages: Vec<Message>,
    ) -> Result<(String, bool), String> {
        let resp = self.complete(messages).await;
        match resp {
            Ok(response) => {
                if self.stream {
                    self.handle_stream(app_handle, response).await
                } else {
                    Self::handle_non_stream(response).await
                }
            }
            Err(e) => Err(e),
        }
    }
}
