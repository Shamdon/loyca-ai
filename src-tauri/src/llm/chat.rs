use crate::{
    llm::{
        client::{LLMClient, CANCELLATION_TOKEN},
        model::Message,
        system_prompts::CHAT_SYSTEM_PROMPT,
    },
    sql,
};
use tauri::AppHandle;

#[tauri::command]
pub async fn call_model(
    app_handle: AppHandle,
    prompt: String,
    stream: Option<bool>,
) -> Result<String, String> {
    let system_prompt = CHAT_SYSTEM_PROMPT;

    let global_config = sql::get_config()?;

    let messages = vec![Message::system(system_prompt), Message::user(prompt, None)];
    let llm_client = LLMClient::from_config(global_config, stream.unwrap_or(true));
    llm_client.complete_and_handle(&app_handle, messages).await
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
