use crate::{
    constants::CONTEXT_WINDOW,
    llm::{
        client::{LLMClient, CANCELLATION_TOKEN},
        mcp::McpManager,
        model::{Function, Message, Tool},
        system_prompts::CHAT_SYSTEM_PROMPT,
    },
    sql::{self, model::MessageData},
};
use tauri::{AppHandle, Manager};

// Convert rmcp::model::Tool to our local Tool format
fn convert_mcp_tool(mcp_tool: &rmcp::model::Tool) -> Tool {
    Tool {
        _type: "function".to_string(),
        function: Function {
            name: mcp_tool.name.to_string(),
            description: mcp_tool.description.clone().unwrap_or_default().to_string(),
            parameters: serde_json::Value::Object((*mcp_tool.input_schema).clone()),
        },
    }
}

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
        let history = sql::queries::get_messages_by_session_id(session_id)?;
        for msg in history.iter().take(CONTEXT_WINDOW) {
            messages.push(if msg.role == "user" {
                Message::user(msg.content.clone(), None)
            } else {
                Message::assistant(msg.content.clone(), None)
            });
        }
        session_id
    } else {
        let mut title = prompt.clone();
        title.truncate(20);
        sql::queries::insert_chat_session(title)?
    };

    messages.push(Message::user(prompt.clone(), None));

    // Get all MCP tools and convert them to the expected format
    let mcp_manager = app_handle.state::<McpManager>();
    let mcp_tools = match mcp_manager.get_all_tools().await {
        Ok(tools_map) => {
            let mut converted_tools = Vec::new();
            for (_, tools) in tools_map {
                for tool in tools {
                    converted_tools.push(convert_mcp_tool(&tool));
                }
            }

            Some(converted_tools)
        }
        Err(e) => {
            eprintln!("Failed to get MCP tools: {}", e);
            None
        }
    };

    let llm_client = LLMClient::from_config(global_config, stream.unwrap_or(true), mcp_tools, 0.0);
    match llm_client.complete_and_handle(&app_handle, messages).await {
        Ok((content, was_interrupted)) => {
            if !was_interrupted {
                // store messages + response into the database
                sql::queries::insert_message(MessageData {
                    id: None,
                    session_id: actual_session_id,
                    role: "user".to_string(),
                    content: prompt,
                    created_at: chrono::Utc::now(),
                })?;
                // assistant message
                sql::queries::insert_message(MessageData {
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
