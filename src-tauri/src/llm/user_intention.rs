use std::collections::HashSet;

use crate::constants::{EMBEDDING_SIZE, JACCARD_SIMILARITY_THRESHOLD};
use crate::embedding::create_embedding_internal;
use crate::utils;
use chrono::{DateTime, Duration, Utc};
use tauri::AppHandle;

use crate::sql::{self, sql_types::UserIntentionHistory};
use crate::types::{ApiResponse, Content, LLMRequest, Message};

fn get_user_intention_system_prompt() -> String {
    r#"You are Loyca.ai, an AI assistant that analyzes user behavior patterns based on application usage and transitions to determine user intention and current state.

Given a series of app transitions with their associated focus times and window information (descriptions, categories, keywords), your task is to:

1. Analyze the user's intention - what they are trying to accomplish
2. Determine their current state based on their behavior patterns
3. Extract the most relevant keywords from the entire session

User States:
- flowing: User is in a productive flow state, switching between related tasks smoothly
- struggling: User is frequently switching between apps, seems distracted or having difficulty focusing
- idle: User has minimal activity or is in passive consumption mode
- focused: User is concentrated on a single task or related set of tasks
- learning: User is actively consuming educational content or documentation
- communicating: User is primarily engaged in communication activities (email, chat, video calls)
- entertaining: User is engaged in leisure activities or entertainment

Your response must be in the following format:
<intention>Brief description of what the user is trying to accomplish</intention>
<state>One of: flowing, struggling, idle, focused, learning, communicating, entertaining</state>
<keywords>Most relevant keywords from the entire session, comma-separated</keywords>"#.to_string()
}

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
    let transitions = sql::get_transitions_in_time_window(start_time, end_time)?;

    if transitions.is_empty() {
        return Err("No transitions found in the specified time window".to_string());
    }

    // Build context from transitions and associated window info
    let mut context_parts = Vec::new();
    let mut all_keywords_set = HashSet::new();

    for transition in &transitions {
        // Get window info for both from_pid and to_pid around the transition time
        let from_info =
            sql::get_window_info_near_time(transition.from_pid, transition.created_at, 5);

        match from_info {
            Ok(window_info) => {
                // substract transition.duration_since_last (integer) to created_at time
                let initial_time = window_info.created_at
                    - Duration::seconds(transition.duration_since_last as i64);

                let transition_context = format!(
                    "{} - Application \"{}\":\n  - Focus time: {} seconds\n  - Description: {}\n  - Category: {}\n\n",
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
    if let Ok(app) = sql::get_currently_focused_app(None) {
        if app.focus_time >= 10 {
            let window_info = sql::get_window_info_near_time(app.pid, app.updated_at, 5)?;

            let initial_time = app.updated_at - Duration::seconds(app.focus_time);

            let transition_context = format!(
                "{} - Application \"{}\":\n  - Focus time: {} seconds\n  - Description: {}\n  - Category: {}\n\n",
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

    let last_intentions = sql::get_recent_user_intentions(2).unwrap();

    let mut additional_context = String::new();
    let mut last_keywords_set = HashSet::new();
    if !last_intentions.is_empty() {
        additional_context.push_str("\nRecent context from previous intentions:\n");
        for intention in &last_intentions {
            additional_context.push_str(&format!(
                "- {} Intention: {}, State: {}\n",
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
        additional_context.push_str("\n");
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
        "Analyze the following user activity pattern from {} to {}:\n\n{}{}\n\nAll Keywords: {}",
        start_time.format("%H:%M:%S"),
        end_time.format("%H:%M:%S"),
        additional_context,
        context_parts.join("\n"),
        all_keywords_set.into_iter().collect::<Vec<String>>().join(", ")
    );

    #[cfg(debug_assertions)]
    println!("User intention prompt:\n{}", user_prompt);

    // Prepare messages for LLM
    let mut messages = Vec::new();

    // System message
    messages.push(Message {
        role: "system".to_string(),
        content: vec![Content {
            content_type: "text".to_string(),
            text: Some(get_user_intention_system_prompt()),
            image_url: None,
        }],
    });

    // User message
    messages.push(Message {
        role: "user".to_string(),
        content: vec![Content {
            content_type: "text".to_string(),
            text: Some(user_prompt),
            image_url: None,
        }],
    });

    // Get LLM response using the same pattern as image_analysis
    let config = sql::get_config().map_err(|e| format!("Failed to get config: {}", e))?;

    let request_body = LLMRequest {
        stream: Some(false),
        model: Some(config.model),
        messages: messages,
    };

    let client = reqwest::Client::new();
    let mut full_url = config.base_url;
    full_url.push_str("/v1/chat/completions");

    let response = client
        .post(full_url)
        .header("Content-Type", "application/json")
        .header("Authorization", format!("Bearer {}", config.api_key))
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
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    let llm_response = if let Some(choice) = api_response.choices.first() {
        choice.message.content.clone()
    } else {
        return Err("No response content received from API".to_string());
    };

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
    let intention = utils::extract_xml_tag_content(response, "intention")
        .ok_or("Failed to parse intention from LLM response")?;

    let state = utils::extract_xml_tag_content(response, "state")
        .ok_or("Failed to parse state from LLM response")?;

    let keywords = utils::extract_xml_tag_content(response, "keywords").unwrap_or_default();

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
    let id = sql::save_user_intention_history(&intention_data)?;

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
    sql::get_recent_user_intentions(actual_limit)
        .map_err(|e| format!("Failed to fetch user intentions: {}", e))
}
