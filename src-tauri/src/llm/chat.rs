use crate::{
    constants::CONTEXT_WINDOW,
    llm::{
        client::{LLMClient, CANCELLATION_TOKEN},
        model::Message,
        system_prompts::CHAT_SYSTEM_PROMPT,
    },
    sql::{self, sql_types::MessageData},
};
use tauri::AppHandle;

#[tauri::command]
pub async fn call_model(
    app_handle: AppHandle,
    prompt: String,
    stream: Option<bool>,
    session_id: Option<i64>,
) -> Result<i64, String> {
    let system_prompt = CHAT_SYSTEM_PROMPT;

    let global_config = sql::get_config()?;
    let mut messages = vec![Message::system(system_prompt)];

    let actual_session_id = if let Some(session_id) = session_id {
        let history = sql::get_messages_by_session_id(session_id)?;
        for msg in history.iter().take(CONTEXT_WINDOW) {
            messages.push(if msg.role == "user" {
                Message::user(msg.content.clone(), None)
            } else {
                Message::assistant(msg.content.clone())
            });
        }
        session_id
    } else {
        let mut title = prompt.clone();
        title.truncate(20);
        sql::insert_chat_session(title)?
    };

    messages.push(Message::user(prompt.clone(), None));

    let llm_client = LLMClient::from_config(global_config, stream.unwrap_or(true));
    match llm_client.complete_and_handle(&app_handle, messages).await {
        Ok((content, was_interrupted)) => {
            if !was_interrupted {
                // store messages + response into the database
                sql::insert_message(MessageData {
                    id: None,
                    session_id: actual_session_id,
                    role: "user".to_string(),
                    content: prompt,
                    created_at: chrono::Utc::now(),
                })?;
                // assistant message
                sql::insert_message(MessageData {
                    id: None,
                    session_id: actual_session_id,
                    role: "assistant".to_string(),
                    content: content.clone(),
                    created_at: chrono::Utc::now(),
                })?;
            }
            Ok(actual_session_id)
        }
        Err(err) => Err(err.to_string()),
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
