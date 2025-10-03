use chrono::{Datelike, Timelike, Utc};
use tauri::{AppHandle, Emitter};

use crate::{
    contextual_bandit::context::BanditContext,
    llm::{chat::call_model, system_prompts::SUGGESTIONS_SYSTEM_PROMPT},
};

pub async fn call_model_for_suggestions(
    app_handle: AppHandle,
    bandit_context: BanditContext,
) -> Result<i64, String> {
    let prompt = format!(
            "Hello!\n<intention>{}</intention>\n<user_state>{}</user_state>\n<screenshot>{}</screenshot>\n",
            bandit_context.last_user_intention_str,
            bandit_context.user_state,
            bandit_context.app_description_str
        );

    app_handle
        .emit("suggestion", -1)
        .map_err(|e| format!("Failed to emit suggestion event: {}", e))?;

    let session_id = call_model(
        app_handle.clone(),
        prompt,
        Some(true),
        None,
        Some(SUGGESTIONS_SYSTEM_PROMPT),
    )
    .await?;

    app_handle
        .emit("suggestion", session_id)
        .map_err(|e| format!("Failed to emit suggestion event: {}", e))?;

    Ok(session_id)
}

/// Generate a suggestion
#[tauri::command]
pub async fn generate_fake_suggestion(
    app_handle: AppHandle,
    user_state: String,
    user_intention: String,
    app_description: String,
) -> Result<String, String> {
    let now = Utc::now();

    let context = BanditContext {
        user_state,
        app_category: "other".to_string(),
        focus_time: 60,
        total_focus_time: 120,
        duration_since_last: 30,
        num_transitions: 2,
        most_frequent_category: "work".to_string(),
        jaccard_similarity: 0.8,
        window_keywords: vec!["work".to_string(), "productivity".to_string()],
        user_keywords: vec!["work".to_string(), "productivity".to_string()],
        user_intention_embedding: vec![0.0; 384],
        hour_of_day: now.hour(),
        day_of_week: now.weekday().num_days_from_monday(),
        last_user_intention_str: user_intention,
        app_description_str: app_description,
    };
    call_model_for_suggestions(app_handle.clone(), context).await?;
    Ok("Suggestion generated".to_string())
}
