use std::collections::HashSet;

use crate::constants::{EMBEDDING_SIZE, JACCARD_SIMILARITY_THRESHOLD};
use crate::embedding::create_embedding_internal;
use crate::helpers;
use crate::llm::system_prompts::USER_INTENTION_SYSTEM_PROMPT;
use chrono::{DateTime, Duration, Utc};
use tauri::AppHandle;

use crate::llm::client::LLMClient;
use crate::llm::model::Message;
use crate::sql::{self, model::UserIntentionHistory};

/// Extracts user intention and state from app transitions at a specific time
async fn extract_user_intention_at_time(
    app_handle: &AppHandle,
    target_time: DateTime<Utc>,
    time_window_minutes: i32,
) -> Result<UserIntentionHistory, String> {
    // Calculate time window
    let start_time = target_time - chrono::Duration::minutes(time_window_minutes as i64);
    let end_time = target_time + chrono::Duration::minutes(5); // Small buffer for current activity

    // Get app transitions in the time window
    let transitions = sql::queries::get_transitions_in_time_window(start_time, end_time)?;

    if transitions.is_empty() {
        return Err("No transitions found in the specified time window".to_string());
    }

    // Build context from transitions and associated window info
    let mut context_parts = Vec::new();
    let mut all_keywords_set = HashSet::new();

    for transition in &transitions {
        // Get window info for both from_pid and to_pid around the transition time
        let from_info =
            sql::queries::get_window_info_near_time(transition.from_pid, transition.created_at, 5);

        match from_info {
            Ok(window_info) => {
                // substract transition.duration_since_last (integer) to created_at time
                let initial_time = window_info.created_at
                    - Duration::seconds(transition.duration_since_last as i64);

                let transition_context = format!(
                    "<application>\n  <time>{}</time>\n  <name>{}</name>\n  <focus_time>{}</focus_time>\n  <description>{}</description>\n  <category>{}</category>\n</application>\n\n",
                    initial_time.format("%H:%M:%S"),
                    &window_info.title,
                    transition.duration_since_last,
                    &window_info.llm_description,
                    &window_info.llm_category
                );

                context_parts.push(transition_context);

                // Collect keywords
                all_keywords_set.extend(
                    window_info
                        .llm_keywords
                        .split(',')
                        .map(|s| s.trim().to_string()),
                );
            }
            Err(_) => {
                continue;
            }
        }
    }

    // Add current app only if focus time is >=10 seconds
    if let Ok(app) = sql::queries::get_currently_focused_app(None) {
        if app.focus_time >= 10 {
            let window_info = sql::queries::get_window_info_near_time(app.pid, app.updated_at, 5)?;

            let initial_time = app.updated_at - Duration::seconds(app.focus_time);

            let transition_context = format!(
                "  <application>\n   <time>{}</time>\n   <title>{}</title>\n   <focus_time>{} seconds</focus_time>\n   <description>{}</description>\n   <category>{}</category>\n  </application>\n\n",
                initial_time.format("%H:%M:%S"),
                &window_info.title,
                app.focus_time,
                &window_info.llm_description,
                &window_info.llm_category
            );

            context_parts.push(transition_context);

            // Collect keywords
            all_keywords_set.extend(
                window_info
                    .llm_keywords
                    .split(',')
                    .map(|s| s.trim().to_string()),
            );
        }
    }

    if context_parts.is_empty() {
        return Err("No screenshot analysis available for the specified time range".to_string());
    }

    let last_intentions = sql::queries::get_recent_user_intentions(2).unwrap();

    let mut additional_context = String::new();
    let mut last_keywords_set = HashSet::new();
    if !last_intentions.is_empty() {
        additional_context.push_str("\n<recent_context>\n");
        for intention in &last_intentions {
            additional_context.push_str(&format!(
                "  <previous_intention time=\"{}\">\n    <intention>{}</intention>\n    <state>{}</state>\n  </previous_intention>\n",
                intention.created_at.format("%H:%M:%S"),
                intention.llm_user_intention,
                intention.llm_user_state
            ));
            last_keywords_set.extend(
                intention
                    .llm_keywords
                    .split(',')
                    .map(|s| s.trim().to_string()),
            );
        }
        additional_context.push_str("</recent_context>\n\n");
    }

    // Jaccard similarity calculation
    let mut jaccard_similarity = 0.0;
    if !last_keywords_set.is_empty() {
        let intersection = last_keywords_set.intersection(&all_keywords_set).count();
        let union = last_keywords_set.union(&all_keywords_set).count();
        jaccard_similarity = intersection as f64 / union as f64;
    }

    if jaccard_similarity > JACCARD_SIMILARITY_THRESHOLD {
        return Err(format!(
            "User intention: Skipped due to high similarity in keywords ({:.2} > {:.2} Jaccard Similarity)",
            jaccard_similarity, JACCARD_SIMILARITY_THRESHOLD
        ));
    }

    // Create the prompt
    let user_prompt =
        format!(
        "<analysis_request>\n  <time_window>\n    <start>{}</start>\n    <end>{}</end>\n  </time_window>\n\n{}<applications>\n{}</applications>\n\n  <all_keywords>{}</all_keywords>\n</analysis_request>\n\nRemember, you MUST use XML tags <intention>, <state>, and <keywords> in your response.",
        start_time.format("%H:%M:%S"),
        end_time.format("%H:%M:%S"),
        additional_context,
        context_parts.join(""),
        all_keywords_set.into_iter().collect::<Vec<String>>().join(", ")
    );

    #[cfg(debug_assertions)]
    println!("User intention prompt:\n{}", user_prompt);

    // Prepare messages for LLM
    let mut messages = Vec::new();

    // System message
    messages.push(Message::system(USER_INTENTION_SYSTEM_PROMPT));

    // User message
    messages.push(Message::user(user_prompt, None));

    // Get LLM response using the same pattern as image_analysis
    let global_config = sql::get_config()?;

    let llm_client = LLMClient::from_config(global_config, false, None);

    let (llm_response, _) = llm_client
        .complete_and_handle(&app_handle, messages)
        .await?;

    // Parse the response
    let (intention, state, keywords) = parse_intention_response(&llm_response)?;

    let user_intention_embedding = create_embedding_internal(&app_handle, intention.clone(), true)
        .await
        .unwrap_or_else(|_e| {
            #[cfg(debug_assertions)]
            println!("Failed to create embedding for description: {}", _e);
            vec![0.0; EMBEDDING_SIZE]
        });

    // Create and return the result
    Ok(UserIntentionHistory {
        id: None,
        llm_user_intention: intention,
        llm_user_state: state,
        llm_keywords: keywords,
        created_at: target_time,
        user_intention_embedding,
    })
}

/// Parses the LLM response to extract intention, state, and keywords
fn parse_intention_response(response: &str) -> Result<(String, String, String), String> {
    let intention = helpers::extract_xml_tag_content(response, "intention")
        .ok_or("Failed to parse intention from LLM response")?;

    let state = helpers::extract_xml_tag_content(response, "state")
        .ok_or("Failed to parse state from LLM response")?;

    let keywords = helpers::extract_xml_tag_content(response, "keywords").unwrap_or_default();

    // Validate state
    let valid_states = [
        "flowing",
        "struggling",
        "idle",
        "focused",
        "learning",
        "communicating",
        "entertaining",
    ];
    if !valid_states.contains(&state.as_str()) {
        return Err(format!(
            "Invalid state '{}'. Must be one of: {}",
            state,
            valid_states.join(", ")
        ));
    }

    Ok((intention, state, keywords))
}

/// Analyzes user intention for the current time with a default time window
pub async fn analyze_current_user_intention(
    app_handle: &AppHandle,
    time_window_minutes: Option<i32>,
) -> Result<UserIntentionHistory, String> {
    let window = time_window_minutes.unwrap_or(15);
    let current_time = chrono::Utc::now();

    // Extract user intention
    let intention_data = extract_user_intention_at_time(&app_handle, current_time, window).await?;

    // Save to database
    let id = sql::queries::save_user_intention_history(&intention_data)?;

    // Return the saved data with ID
    Ok(UserIntentionHistory {
        id: Some(id),
        ..intention_data
    })
}

/// Tauri command to analyze and save user intention
#[tauri::command]
pub async fn analyze_user_intention_command(
    app_handle: tauri::AppHandle,
    time_window_minutes: Option<i32>,
) -> Result<UserIntentionHistory, String> {
    analyze_current_user_intention(&app_handle, time_window_minutes).await
}

/// Tauri command to get recent user intentions
#[tauri::command]
pub async fn get_user_intentions_command(
    limit: Option<u32>,
) -> Result<Vec<UserIntentionHistory>, String> {
    let actual_limit = limit.unwrap_or(10);
    sql::queries::get_recent_user_intentions(actual_limit)
        .map_err(|e| format!("Failed to fetch user intentions: {}", e))
}
