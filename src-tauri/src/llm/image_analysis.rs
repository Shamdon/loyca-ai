use crate::constants::{SIMILARITY_THRESHOLD, TIME_DIFFERENCE_THRESHOLD, WINDOW_LABELS};
use crate::sql::sql_types::WindowInfoData;
use crate::types::{ApiResponse, Content, ImageUrl, LLMRequest, Message};
use crate::{sql, utils, window_manager};
use chrono;
use once_cell::sync::Lazy;
use screenshots::Screen;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

static ANALYSIS_IN_PROGRESS: Lazy<Arc<Mutex<bool>>> = Lazy::new(|| Arc::new(Mutex::new(false)));

struct AnalysisResult {
    description: String,
    keywords: String,
    category: String,
}

#[tauri::command]
pub async fn take_screenshot(app_handle: AppHandle, screen_type: String) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let _guard = window_manager::linux::ScreenshotGuard::new()
        .map_err(|e| format!("Failed to activate screenshot guard: {}", e))?;

    let screens = Screen::all().map_err(|e| format!("Failed to get screens: {}", e))?;

    if screens.is_empty() {
        return Err("No screens found".to_string());
    }

    let (raw_image, window_info_opt) = match screen_type.as_str() {
        "fullscreen" => {
            let screen = &screens[0]; // Use primary screen
            let image = screen
                .capture()
                .map_err(|e| format!("Failed to capture screen: {}", e))?;

            // Convert from screenshots::image (v0.24.9) to image (v0.25.8)
            let raw_image =
                image::RgbaImage::from_raw(image.width(), image.height(), image.into_raw())
                    .ok_or_else(|| "Failed to convert image format".to_string())?;

            (raw_image, None)
        }
        "window" => {
            let image = window_manager::capture_active_window()
                .map_err(|e| format!("Failed to capture active window: {}", e))?;
            let window_info = window_manager::get_active_window_info()
                .map_err(|e| format!("Failed to get active window info: {}", e))?;
            (image, Some(window_info))
        }
        _ => return Err("Invalid screen type. Use 'fullscreen' or 'window'".to_string()),
    };

    let data_url = utils::image_to_url(raw_image)?;

    if let Some(window_info) = window_info_opt {
        match sql::add_app(window_info.pid, &window_info.process_name) {
            Ok(_) => {
                let data_url_clone = data_url.clone();

                let window_info_data = sql::sql_types::WindowInfoData {
                    title: window_info.title.clone(),
                    process_name: window_info.process_name.clone(),
                    app_pid: window_info.pid,
                    screenshot_url: data_url.clone(),
                    focus_time: 0,
                    llm_description: String::new(),
                    llm_keywords: String::new(),
                    llm_category: String::new(),
                    created_at: chrono::Utc::now(),
                };

                // Spawn the analysis in the background
                tokio::spawn(async move {
                    match analyze_image(&app_handle, &window_info_data).await {
                        Ok(analysis_result) => {
                            let payload = serde_json::json!({
                                "description": analysis_result.description,
                                "keywords": analysis_result.keywords,
                                "category": analysis_result.category,
                                "imagePreview": &data_url_clone,
                                "error": ""
                            });
                            app_handle
                                .emit("llm-response", payload)
                                .map_err(|e| format!("Failed to emit llm-response event: {}", e))
                                .unwrap();

                            // Save to database
                            let mut updated_window_info = window_info_data;
                            updated_window_info.llm_description = analysis_result.description;
                            updated_window_info.llm_keywords = analysis_result.keywords;
                            updated_window_info.llm_category = analysis_result.category;
                            sql::insert_llm_window_info(updated_window_info).unwrap();
                        }
                        Err(e) => {
                            if e.contains("Avoiding reprocessing")
                                || e.contains("already in progress")
                            {
                                #[cfg(debug_assertions)]
                                println!("{}", e);
                                return;
                            }

                            #[cfg(debug_assertions)]
                            println!("LLM error: {}", e);

                            let payload = serde_json::json!({
                                "description": "",
                                "keywords": "",
                                "category": "",
                                "imagePreview": &data_url_clone,
                                "error": format!("{}", e)
                            });

                            app_handle
                                .emit("llm-response", payload)
                                .map_err(|e| format!("Failed to emit error response event: {}", e))
                                .unwrap();
                        }
                    }
                });
            }

            Err(e) => {
                #[cfg(debug_assertions)]
                println!("Failed to add window info: {}", e);

                return Err(format!("Failed to add window info: {}", e));
            }
        }
    }

    Ok(data_url)
}

fn get_system_prompt() -> String {
    r#"You are an AI assistant whose main goal is to describe what the user is doing based on computer screenshots.
For each screenshot, think deeply about what is shown, provide a description, extract the most relevant keywords, and classify the window activity.

For classification, choose the MOST APPROPRIATE category from these options:
- code editor: Writing code, IDE usage
- terminal: Command line, shell operations
- document editor: Word processing, writing documents
- spreadsheets: Excel, Google Sheets, data tables
- database tools: SQL editors, database management (actual tools, not reading about databases)
- email app: Email clients, composing/reading emails
- chat/messaging: Slack, Discord, instant messaging
- video conferencing: Zoom, Teams, video calls
- file manager: File explorers, directory browsing
- music streaming: Spotify, Apple Music, audio streaming
- video streaming: YouTube, Netflix, video content
- social media: Twitter, Facebook, Instagram, LinkedIn
- online shopping: E-commerce, shopping websites
- research/browsing: Web browsing, reading articles, StackOverflow, documentation
- game: Gaming applications
- other: Anything that doesn't fit the above categories

Your answer must use <description> tags for the description, <keywords> tags for keywords, and <category> tags for classification."#.to_string()
}

/// Returns few-shot example messages for keyword extraction
fn get_few_shot_messages(app_handle: &AppHandle) -> Result<Vec<Message>, String> {
    let mut messages = Vec::new();

    // System message
    messages.push(Message {
        role: "system".to_string(),
        content: vec![Content {
            content_type: "text".to_string(),
            text: Some(get_system_prompt()),
            image_url: None,
        }],
    });

    // Example 1: Code Editor
    let code_editor_path =
        utils::resolve_resource(app_handle, "assets/screenshot_examples/code-editor.png")?;
    messages.push(Message {
        role: "user".to_string(),
        content: vec![
            Content {
                content_type: "text".to_string(),
                text: Some("This application whose process name is \"dev.zed.Zed\" has the following title: \"loyca-ai - sql.rs\". Extract keywords.".to_string()),
                image_url: None,
            },
            Content {
                content_type: "image_url".to_string(),
                text: None,
                image_url: Some(ImageUrl {
                    url: utils::image_path_to_url(code_editor_path.as_str())?,
                }),
            },
        ],
    });

    messages.push(Message {
        role: "assistant".to_string(),
        content: vec![Content {
            content_type: "text".to_string(),
            text: Some(r#"<description>
The screenshot shows the Zed code editor with a Rust project named "loyca-ai" open. The user is viewing a file called "sql.rs" located in the "src-tauri/src/sql" directory. The code visible on screen shows database setup functionality for a Tauri application, specifically implementing a SQLite database connection using Rust's OnceCell and Mutex for thread-safe singleton pattern. The code includes imports for standard library components, Tauri-specific modules, and database-related functionality. The file structure and syntax highlighting indicate active software development work on a desktop application with database integration.
</description>
<keywords>Rust, Tauri, SQLite, OnceCell, Mutex, Zed editor, database initialization, src-tauri</keywords>
<category>code editor</category>"#.to_string()),
            image_url: None,
        }],
    });

    // Example 2: Reddit Browser
    let reddit_path = utils::resolve_resource(app_handle, "assets/screenshot_examples/reddit.png")?;
    messages.push(Message {
        role: "user".to_string(),
        content: vec![
            Content {
                content_type: "text".to_string(),
                text: Some("This application whose process name is \"zen\" has the following title: \"Reddit - Zen Browser\". Extract keywords.".to_string()),
                image_url: None,
            },
            Content {
                content_type: "image_url".to_string(),
                text: None,
                image_url: Some(ImageUrl {
                    url: utils::image_path_to_url(reddit_path.as_str())?,
                }),
            },
        ],
    });

    messages.push(Message {
        role: "assistant".to_string(),
        content: vec![Content {
            content_type: "text".to_string(),
            text: Some(r#"<description>
The screenshot shows the Reddit website open in Zen Browser. The user is viewing a humorous meme post that appears to be from a subreddit, featuring an image with text overlay suggesting a dramatic scenario at a fast-food establishment. The Reddit interface is clearly visible with typical elements like upvote/downvote buttons, comment sections, and the characteristic Reddit layout. This represents casual social media browsing behavior, where the user is consuming entertainment content and memes for leisure. The browser shows the standard Reddit dark theme with posts displayed in the familiar card-based layout.
</description>
<keywords>Reddit, Zen Browser, meme, fast-food, entertainment, social media, viral post</keywords>
<category>social media</category>"#.to_string()),
            image_url: None,
        }],
    });

    Ok(messages)
}

async fn analyze_image(
    app_handle: &AppHandle,
    window_info: &WindowInfoData,
) -> Result<AnalysisResult, String> {
    // Check if analysis is already in progress
    {
        let mut is_analyzing = ANALYSIS_IN_PROGRESS.lock().unwrap();
        if *is_analyzing {
            return Err("Image analysis already in progress".to_string());
        }
        *is_analyzing = true;
    }

    // Ensure we reset the flag when function exits, regardless of success or failure
    let _guard = AnalysisGuard;
    let global_config = sql::get_config()?;

    let latest_window_info = sql::get_window_info_by_pid(window_info.app_pid, 1)?;
    let mut previous_description: Option<String> = None;

    if latest_window_info.len() == 1 {
        let latest_window_info = &latest_window_info[0];

        if latest_window_info.app_pid == window_info.app_pid {
            // Check if title and PID match for context enhancement
            if latest_window_info.title == window_info.title
                && latest_window_info.process_name == window_info.process_name
            {
                previous_description = Some(latest_window_info.llm_description.clone());
            }

            // RMS similarity over RGB
            // If both images are not of the same size, this throws an error
            let similarity = utils::image_similarity(
                &window_info.screenshot_url,
                &latest_window_info.screenshot_url,
            )
            .unwrap_or(0.0);

            if similarity > SIMILARITY_THRESHOLD {
                let time_difference =
                    (window_info.created_at - latest_window_info.created_at).as_seconds_f32();

                // if is similar and has passed less than threshold, avoid reprocessing
                if time_difference < TIME_DIFFERENCE_THRESHOLD {
                    return Err(format!(
                        "Avoiding reprocessing (similarity: {}, {:.2} seconds)",
                        similarity, time_difference
                    ));
                }
            } else {
                return Err("Analyze image: Failed to retrieve screenshot URLs".to_string());
            };
        }
    }

    let mut messages = get_few_shot_messages(app_handle)?;

    let mut formated_prompt = format!(
        "This application whose process name is \"{}\" has the following title: \"{}\"",
        window_info.process_name, window_info.title
    );

    formated_prompt.push_str(
        " Extract keywords. Don't forget to use <description>, <keywords>, and <category> tags separately.",
    );

    // Add previous description context if available
    if let Some(prev_desc) = previous_description {
        formated_prompt.push_str(&format!(
            "\n\nPrevious analysis of this same application: {}",
            prev_desc
        ));
    }

    messages.push(Message {
        role: "user".to_string(),
        content: vec![
            Content {
                content_type: "text".to_string(),
                text: Some(formated_prompt),
                image_url: None,
            },
            Content {
                content_type: "image_url".to_string(),
                text: None,
                image_url: Some(ImageUrl {
                    url: window_info.screenshot_url.clone(),
                }),
            },
        ],
    });

    let request_body = LLMRequest {
        stream: Some(false),
        model: Some(global_config.model),
        messages: messages,
    };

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

    let api_response: ApiResponse = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse non-streaming response: {}", e))?;

    let llm_response = if let Some(choice) = api_response.choices.first() {
        choice.message.content.clone()
    } else {
        return Err("No response content received from API".to_string());
    };

    // Parse the response to extract description, keywords, and category
    if let (Some(description), Some(keywords), Some(category_raw)) = (
        utils::extract_xml_tag_content(&llm_response, "description"),
        utils::extract_xml_tag_content(&llm_response, "keywords"),
        utils::extract_xml_tag_content(&llm_response, "category"),
    ) {
        // Normalize the category to ensure it matches one of the valid labels
        let category = if window_info.process_name.contains("loyca-ai") {
            "loyca.ai".to_string()
        } else {
            utils::normalize_category(&category_raw, WINDOW_LABELS)
        };

        Ok(AnalysisResult {
            description,
            keywords,
            category,
        })
    } else {
        #[cfg(debug_assertions)]
        println!(
            "analyze_image: Some of the XML tags are missing: {}",
            llm_response
        );
        Err(format!(
            "Failed to parse XML tags from response: {}",
            llm_response
        ))
    }
}

// Guard struct to ensure the analysis flag is reset when the function exits
struct AnalysisGuard;

impl Drop for AnalysisGuard {
    fn drop(&mut self) {
        let mut is_analyzing = ANALYSIS_IN_PROGRESS.lock().unwrap();
        *is_analyzing = false;
    }
}
