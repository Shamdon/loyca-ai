use tauri::AppHandle;

use crate::types::*;
use crate::utils;

fn get_system_prompt() -> String {
    r#"You are an AI assistant whose main goal is to describe what the user is doing based on computer screenshots.
For each screenshot, think deeply about what is shown, provide a description, and then extract the most relevant keywords.

Your answer must use <description> tags for the description process, while the extracted keywords must be between <keywords> tags."#.to_string()
}

/// Returns few-shot example messages for keyword extraction
pub fn get_few_shot_messages(app_handle: &AppHandle) -> Result<Vec<Message>, String> {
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
The screenshot shows a Rust project inside Zed editor. The user has opened a file sql.rs within the src-tauri/src/sql directory.
The code sets up a SQLite database connection for a Tauri app using OnceCell<Mutex<Connection>> for a thread-safe singleton.
The init function initializes the database, retrieves the app's data directory, opens sqlite.db, and runs setup_database.
</description>
<keywords>Rust, Tauri, SQLite, OnceCell, Mutex, Zed editor, database initialization, src-tauri</keywords>"#.to_string()),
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
The screenshot shows a Reddit post with an image and humorous caption suggesting a dramatic event at a fast-food restaurant.
The user is browsing Reddit posts for entertainment and information.
</description>
<keywords>Reddit, Zen Browser, meme, fast-food, entertainment, social media, viral post</keywords>"#.to_string()),
            image_url: None,
        }],
    });

    Ok(messages)
}
