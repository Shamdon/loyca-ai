use std::collections::HashSet;

use crate::constants::{EMBEDDING_SIZE, JACCARD_SIMILARITY_THRESHOLD};
use crate::embedding::create_embedding_internal;
use crate::helpers;
use crate::llm::system_prompts::USER_INTENTION_SYSTEM_PROMPT;
use chrono::{DateTime, Utc};
use tauri::AppHandle;

use crate::llm::client::LLMClient;
use crate::llm::model::Message;
use crate::sql::{self, model::UserIntentionHistory};

/// Returns few-shot example messages for user intention analysis
fn get_few_shot_messages() -> Vec<Message> {
    let mut messages = Vec::new();

    // System message
    messages.push(Message::system(USER_INTENTION_SYSTEM_PROMPT));

    // Example 1: Development workflow - Flowing state
    let example1_prompt = r#"<analysis_request>
<transitions>3</transitions>
<applications>
<application>
  <name>loyca-ai - main.rs</name>
  <time>245 seconds</time>
  <priority>high</priority>
  <description>A Rust file open in VS Code showing the main function implementation for a Tauri application. The code includes window management setup, database initialization, and background task configuration. Multiple function definitions are visible with proper error handling and async/await patterns.</description>
  <category>code editor</category>
</application>

<application>
  <name>Terminal</name>
  <time>45 seconds</time>
  <priority>medium</priority>
  <description>A terminal window showing successful compilation output from `cargo build`. The build completed without errors and shows timing information for various crate dependencies. The prompt indicates the user is in a Rust project directory.</description>
  <category>terminal</category>
</application>

<application>
  <name>Rust Documentation - std::collections::HashMap</name>
  <time>32 seconds</time>
  <priority>low</priority>
  <description>Official Rust documentation page for HashMap showing method signatures, examples, and implementation details. The page displays comprehensive API documentation with code examples and usage patterns for the HashMap data structure.</description>
  <category>research/browsing</category>
</application>

</applications>

</analysis_request>"#;

    messages.push(Message::user(example1_prompt.to_string(), None));

    messages.push(Message::assistant(
        r#"<intention>User is actively developing a Rust application, implementing core functionality with proper testing and documentation research</intention>
<state>flowing</state>
<keywords>Rust development, Tauri application, HashMap, code implementation, terminal, compilation, API documentation</keywords>"#.to_string(),
        None,
    ));

    // Example 2: Mixed work/entertainment - Work takes priority due to focus time
    let example2_prompt = r#"<analysis_request>
<transitions>4</transitions>
<applications>
<application>
  <name>React Component Optimization - Stack Overflow</name>
  <time>180 seconds</time>
  <priority>high</priority>
  <description>A Stack Overflow page showing a question about React component re-rendering optimization. The page displays code snippets with useCallback and useMemo hooks, along with detailed answers explaining performance implications. Multiple code examples and community discussions are visible.</description>
  <category>research/browsing</category>
</application>

<application>
  <name>YouTube - Lo-fi Hip Hop Radio</name>
  <time>95 seconds</time>
  <priority>medium</priority>
  <description>YouTube is playing a lo-fi hip hop music stream. The video shows an animated character studying with books, and the interface indicates it's a 24/7 live stream designed for background music while working or studying.</description>
  <category>video streaming</category>
</application>

<application>
  <name>Twitter - Timeline</name>
  <time>25 seconds</time>
  <priority>low</priority>
  <description>A brief check of Twitter timeline showing technology-related tweets, including posts about React updates, developer tools, and programming discussions. The user appears to have quickly scrolled through without deep engagement.</description>
  <category>social media</category>
</application>

<application>
  <name>VS Code - components/UserProfile.jsx</name>
  <time>65 seconds</time>
  <priority>medium</priority>
  <description>A React component file is open showing a UserProfile component with performance issues. The code includes multiple useEffect hooks and state updates that could be optimized. Comments indicate the developer is working on implementing the solutions found in their research.</description>
  <category>code editor</category>
</application>

</applications>

</analysis_request>"#;

    messages.push(Message::user(example2_prompt.to_string(), None));

    messages.push(Message::assistant(
        r#"<intention>User is working on React performance optimization, researching solutions while maintaining focus with background music and brief social media checks</intention>
<state>focused</state>
<keywords>React optimization, Stack Overflow, performance, useCallback, useMemo, development, background music, research</keywords>"#.to_string(),
        None,
    ));

    // Example 3: Learning vs Entertainment boundary - Learning takes priority
    let example3_prompt = r#"<analysis_request>
<transitions>3</transitions>
<applications>
<application>
  <name>Python Tutorial - Real Python</name>
  <time>220 seconds</time>
  <priority>high</priority>
  <description>A comprehensive Python tutorial page about async/await programming. The content includes detailed explanations, code examples, and practical use cases. The user appears to be actively reading through the material with the page scrolled to a section about asyncio event loops.</description>
  <category>research/browsing</category>
</application>

<application>
  <name>Reddit - r/Python</name>
  <time>85 seconds</time>
  <priority>medium</priority>
  <description>Reddit's Python community page showing posts about Python libraries, coding challenges, and programming discussions. The user is viewing threads related to async programming and performance optimization, which aligns with their current learning topic.</description>
  <category>social media</category>
</application>

<application>
  <name>Discord - Programming Community</name>
  <time>45 seconds</time>
  <priority>low</priority>
  <description>A Discord server for programming discussions where users share code snippets and ask questions. The visible conversation is about Python asyncio troubleshooting, with community members providing helpful suggestions and code reviews.</description>
  <category>chat/messaging</category>
</application>

</applications>

</analysis_request>"#;

    messages.push(Message::user(example3_prompt.to_string(), None));

    messages.push(Message::assistant(
        r#"<intention>User is learning Python async programming through multiple educational sources and engaging with programming communities for deeper understanding</intention>
<state>learning</state>
<keywords>Python, async programming, asyncio, tutorial, learning, programming community, Reddit, Discord, education</keywords>"#.to_string(),
        None,
    ));

    messages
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
    let transitions = sql::queries::get_transitions_in_time_window(start_time, end_time)?;
    let transitions_str = if transitions.is_empty() {
        "".to_string()
    } else {
        format!("\n<transitions>{}</transitions>\n", transitions.len())
    };

    // Build context from transitions and associated window info
    let mut context_parts = Vec::new();
    let mut all_keywords_set = HashSet::new();

    match sql::queries::get_windows_focus_by_title(start_time, end_time) {
        Ok(window_focus_info) => {
            let total_focus_time = window_focus_info
                .iter()
                .fold(0, |acc, info| acc + info.total_focus_time);
            for window_info in &window_focus_info {
                let percentage =
                    (window_info.total_focus_time as f64 / total_focus_time as f64) * 100.0;

                let priority = |x: f64| {
                    if x > 50.0 {
                        "high"
                    } else if x > 25.0 {
                        "medium"
                    } else {
                        "low"
                    }
                };
                let transition_context = format!(
                        "<application>\n  <name>{}</name>\n  <time>{} seconds</time>\n  <priority>{}</priority>\n  <description>{}</description>\n  <category>{}</category>\n</application>\n\n",
                    &window_info.title,
                    &window_info.total_focus_time,
                    priority(percentage),
                    &window_info.llm_description,
                    &window_info.llm_category,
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
        Err(_) => {}
    }

    // Add current app only if focus time is >=10 seconds
    if let Ok(app) = sql::queries::get_currently_focused_app(None) {
        if app.focus_time >= 10 {
            let window_info = sql::queries::get_window_info_near_time(app.pid, app.updated_at, 5)?;

            let transition_context = format!(
                "<current_application>\n  <name>{}</name>\n  <time>{} seconds</time>\n  <description>{}</description>\n  <category>{}</category>\n</current_application>\n\n",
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

    let last_intentions = sql::queries::get_recent_user_intentions(2, 60).unwrap();

    let mut last_keywords_set = HashSet::new();
    if !last_intentions.is_empty() {
        for intention in &last_intentions {
            last_keywords_set.extend(
                intention
                    .llm_keywords
                    .split(',')
                    .map(|s| s.trim().to_string()),
            );
        }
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
        "<analysis_request>{}<applications>\n{}</applications>\n\n</analysis_request>\n\nRemember, you MUST use XML tags <intention>, <state>, and <keywords> in your response.",
        transitions_str,
        context_parts.join(""),
    );

    #[cfg(debug_assertions)]
    println!("User intention prompt:\n{}", user_prompt);

    // Prepare messages for LLM with few-shot examples
    let mut messages = get_few_shot_messages();

    // Add the actual user prompt
    messages.push(Message::user(user_prompt, None));

    // Get LLM response using the same pattern as image_analysis
    let global_config = sql::get_config()?;

    let llm_client = LLMClient::from_config(global_config, false, None, 0.7);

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
    sql::queries::get_recent_user_intentions(actual_limit, 24 * 60) // one day
        .map_err(|e| format!("Failed to fetch user intentions: {}", e))
}
