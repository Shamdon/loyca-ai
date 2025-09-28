use crate::constants::{
    EMBEDDING_SIZE, IMAGE_SIMILARITY_THRESHOLD, TIME_DIFFERENCE_THRESHOLD, WINDOW_LABELS,
};
use crate::embedding::create_embedding_internal;
use crate::llm::client::LLMClient;
use crate::llm::model::Message;
use crate::llm::system_prompts::IMAGE_ANALYSIS_SYSTEM_PROMPT;
use crate::sql::model::WindowInfoData;
use crate::{helpers, sql, window_manager};
use chrono;
use once_cell::sync::Lazy;
use screenshots::Screen;
use std::sync::{Arc, Mutex};
use tauri::AppHandle;

static ANALYSIS_IN_PROGRESS: Lazy<Arc<Mutex<bool>>> = Lazy::new(|| Arc::new(Mutex::new(false)));

struct AnalysisResult {
    description: String,
    keywords: String,
    category: String,
}

#[tauri::command]
pub async fn take_screenshot(
    app_handle: AppHandle,
    screen_type: String,
) -> Result<WindowInfoData, String> {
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

    let data_url = helpers::image_to_url(raw_image)?;

    if let Some(window_info) = window_info_opt {
        match sql::queries::add_app(window_info.pid, &window_info.process_name) {
            Ok(_) => {
                let window_info_data = WindowInfoData {
                    title: window_info.title.clone(),
                    process_name: window_info.process_name.clone(),
                    app_pid: window_info.pid,
                    screenshot_url: data_url.clone(),
                    focus_time: 0,
                    llm_description: String::new(),
                    llm_keywords: String::new(),
                    llm_category: String::new(),
                    created_at: chrono::Utc::now(),
                    description_embedding: vec![0.0; EMBEDDING_SIZE],
                };

                match analyze_image(&app_handle, &window_info_data).await {
                    Ok(analysis_result) => {
                        let description_embedding = create_embedding_internal(
                            &app_handle,
                            analysis_result.description.clone(),
                            true,
                        )
                        .await
                        .unwrap_or_else(|e| {
                            #[cfg(debug_assertions)]
                            println!("Failed to create embedding for description: {}", e);
                            vec![0.0; EMBEDDING_SIZE]
                        });

                        // Save to database
                        let mut updated_window_info = window_info_data;
                        updated_window_info.llm_description = analysis_result.description;
                        updated_window_info.llm_keywords = analysis_result.keywords;
                        updated_window_info.llm_category = analysis_result.category;
                        updated_window_info.description_embedding = description_embedding;
                        sql::queries::update_llm_window_info(updated_window_info.clone()).unwrap();

                        return Ok(updated_window_info);
                    }
                    Err(e) => {
                        #[cfg(debug_assertions)]
                        println!("{}", e);

                        return Err(format!("Failed to analyze image: {}", e));
                    }
                }
            }

            Err(e) => {
                #[cfg(debug_assertions)]
                println!("Failed to add app info: {}", e);

                return Err(format!("Failed to add app info: {}", e));
            }
        }
    }
    return Err("Failed to get window info".to_string());
}

/// Returns few-shot example messages for keyword extraction
fn get_few_shot_messages(app_handle: &AppHandle) -> Result<Vec<Message>, String> {
    let mut messages = Vec::new();

    // System message
    messages.push(Message::system(IMAGE_ANALYSIS_SYSTEM_PROMPT));

    // Example 1: Code Editor
    let code_editor_path =
        helpers::resolve_resource(app_handle, "assets/screenshot_examples/code-editor.png")?;

    if let Ok(image_url) = helpers::image_path_to_url(code_editor_path.as_str()) {
        messages.push(Message::user(
            "This application whose process name is \"dev.zed.Zed\" has the following title: \"loyca-ai - sql.rs\". Extract keywords.".to_string(),
            Some(image_url),
        ));
    };

    messages.push(Message::assistant(
r#"<description>
The screenshot shows the Zed code editor with a Rust project named "loyca-ai" open. The user is viewing a file called "sql.rs" located in the "src-tauri/src/sql" directory. The code visible on screen shows database setup functionality for a Tauri application, specifically implementing a SQLite database connection using Rust's OnceCell and Mutex for thread-safe singleton pattern. The code includes imports for standard library components, Tauri-specific modules, and database-related functionality. The file structure and syntax highlighting indicate active software development work on a desktop application with database integration.
</description>
<keywords>Rust, Tauri, SQLite, OnceCell, Mutex, Zed editor, database initialization, src-tauri</keywords>
<category>code editor</category>"#,
    None
    ));

    // Example 2: Reddit Browser
    let reddit_path =
        helpers::resolve_resource(app_handle, "assets/screenshot_examples/reddit.png")?;

    if let Ok(image_url) = helpers::image_path_to_url(reddit_path.as_str()) {
        messages.push(Message::user(
            "This application whose process name is \"dev.zed.Zed\" has the following title: \"loyca-ai - sql.rs\". Extract keywords.".to_string(),
            Some(image_url),
        ));
    };

    messages.push(Message::assistant(
r#"<description>
The screenshot shows the Reddit website open in Zen Browser. The user is viewing a humorous meme post that appears to be from a subreddit, featuring an image with text overlay suggesting a dramatic scenario at a fast-food establishment. The Reddit interface is clearly visible with typical elements like upvote/downvote buttons, comment sections, and the characteristic Reddit layout. This represents casual social media browsing behavior, where the user is consuming entertainment content and memes for leisure. The browser shows the standard Reddit dark theme with posts displayed in the familiar card-based layout.
</description>
<keywords>Reddit, Zen Browser, meme, fast-food, entertainment, social media, viral post</keywords>
<category>social media</category>"#,
    None
    ));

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

    let latest_window_info = sql::queries::get_window_info_by_pid(window_info.app_pid, 1)?;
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
            let similarity = helpers::image_similarity(
                &window_info.screenshot_url,
                &latest_window_info.screenshot_url,
            )
            .unwrap_or(0.0);

            if similarity > IMAGE_SIMILARITY_THRESHOLD {
                let time_difference =
                    (window_info.created_at - latest_window_info.created_at).as_seconds_f32();

                // if is similar and has passed less than threshold, avoid reprocessing
                if time_difference < TIME_DIFFERENCE_THRESHOLD {
                    return Err(format!(
                        "Avoiding reprocessing (similarity: {:.2} > {:.2}, time {:.1} > {:.1} seconds)",
                        similarity,
                        IMAGE_SIMILARITY_THRESHOLD,
                        time_difference,
                        TIME_DIFFERENCE_THRESHOLD
                    ));
                }
            }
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

    messages.push(Message::user(
        formated_prompt,
        Some(window_info.screenshot_url.clone()),
    ));

    let llm_client = LLMClient::from_config(global_config, false, None);

    let (llm_response, _) = llm_client
        .complete_and_handle(&app_handle, messages)
        .await?;

    // Parse the response to extract description, keywords, and category
    if let (Some(description), Some(keywords), Some(category_raw)) = (
        helpers::extract_xml_tag_content(&llm_response, "description"),
        helpers::extract_xml_tag_content(&llm_response, "keywords"),
        helpers::extract_xml_tag_content(&llm_response, "category"),
    ) {
        // Normalize the category to ensure it matches one of the valid labels
        let category = if window_info.process_name.contains("loyca-ai") {
            "loyca.ai".to_string()
        } else {
            helpers::normalize_category(&category_raw, WINDOW_LABELS)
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
