use crate::utils;
use chrono::{DateTime, Duration, Utc};
use tauri::{AppHandle, Emitter};

use crate::sql::{sql, sql_types::UserIntentionHistory};
use crate::types::{ApiResponse, Content, LLMRequest, Message};

fn get_user_intention_system_prompt() -> String {
    r#"You are an AI assistant that analyzes user behavior patterns based on application usage and transitions to determine user intention and current state.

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

Your response must be in the following format:
<intention>Brief description of what the user is trying to accomplish</intention>
<state>One of: flowing, struggling, idle, focused, learning, communicating</state>
<keywords>Most relevant keywords from the entire session, comma-separated</keywords>"#.to_string()
}

/// Extracts user intention and state from app transitions at a specific time
pub async fn extract_user_intention_at_time(
    _app_handle: &AppHandle,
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
    let mut all_keywords = Vec::new();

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
                    "{} - Application {}:\n  - Focus time: {}\n  - Description: {}\n  - Category: {}\n\n",
                    initial_time.format("%H:%M:%S"),
                    &window_info.title,
                    transition.duration_since_last,
                    &window_info.llm_description,
                    &window_info.llm_category
                );

                context_parts.push(transition_context);

                // Collect keywords
                all_keywords.extend(
                    window_info
                        .llm_keywords
                        .split(',')
                        .map(|s| s.trim().to_string()),
                );
            }
            Err(_) => {
                #[cfg(debug_assertions)]
                println!("Failed to get window info for PID {}", transition.from_pid);
            }
        }
    }

    // Create the prompt
    let user_prompt = format!(
        "Analyze the following user activity pattern from {} to {}:\n\n{}",
        start_time.format("%H:%M:%S"),
        end_time.format("%H:%M:%S"),
        context_parts.join("\n")
    );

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

    // Create and return the result
    Ok(UserIntentionHistory {
        id: None,
        llm_user_intention: intention,
        llm_user_state: state,
        llm_keywords: Some(keywords),
        created_at: target_time,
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
) -> Result<UserIntentionHistory, String> {
    let current_time = chrono::Utc::now();
    extract_user_intention_at_time(app_handle, current_time, 120).await
}

/// Tauri command to analyze and save user intention
#[tauri::command]
pub async fn analyze_user_intention_command(
    app_handle: tauri::AppHandle,
    time_window_minutes: Option<i32>,
) -> Result<UserIntentionHistory, String> {
    let window = time_window_minutes.unwrap_or(120);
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

/// Tauri command to get recent user intentions
#[tauri::command]
pub async fn get_user_intentions_command(
    limit: Option<u32>,
) -> Result<Vec<UserIntentionHistory>, String> {
    let actual_limit = limit.unwrap_or(10);
    sql::get_recent_user_intentions(actual_limit)
}

/// Starts automatic user intention analysis at regular intervals
pub async fn start_automatic_intention_analysis(
    app_handle: AppHandle,
    interval_minutes: u64,
) -> Result<(), String> {
    let app_handle_clone = app_handle.clone();

    tokio::spawn(async move {
        let mut interval =
            tokio::time::interval(tokio::time::Duration::from_secs(interval_minutes * 60));

        loop {
            interval.tick().await;

            match analyze_current_user_intention(&app_handle_clone).await {
                Ok(intention_data) => {
                    // Save to database
                    if let Err(e) = sql::save_user_intention_history(&intention_data) {
                        #[cfg(debug_assertions)]
                        eprintln!("Failed to save user intention: {}", e);
                        continue;
                    }

                    #[cfg(debug_assertions)]
                    println!(
                        "Automatic analysis: {} - {}",
                        intention_data.llm_user_state, intention_data.llm_user_intention
                    );

                    // Emit event to frontend
                    if let Err(e) = app_handle_clone.emit("user-intention-updated", &intention_data)
                    {
                        #[cfg(debug_assertions)]
                        eprintln!("Failed to emit user intention event: {}", e);
                    }
                }
                Err(e) => {
                    // Don't log every error as it's normal to have periods without transitions
                    if !e.contains("No transitions found") {
                        #[cfg(debug_assertions)]
                        eprintln!("User intention analysis failed: {}", e);
                    }
                }
            }
        }
    });

    Ok(())
}

/// Tauri command to start automatic user intention analysis
#[tauri::command]
pub async fn start_intention_analysis_command(
    app_handle: tauri::AppHandle,
    interval_minutes: Option<u64>,
) -> Result<String, String> {
    let interval = interval_minutes.unwrap_or(1); // Default 15 minutes
    start_automatic_intention_analysis(app_handle, interval).await?;

    #[cfg(debug_assertions)]
    println!("Automatic analysis started");

    Ok(format!(
        "Started automatic user intention analysis with {} minute intervals",
        interval
    ))
}
