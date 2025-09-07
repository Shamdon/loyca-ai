use tauri::AppHandle;

use crate::types::*;
use crate::utils;

fn get_system_prompt() -> String {
    r#"You are an AI assistant which main goal is to describe what the user is doing based on computer screenshots. For each screenshot, think deeply why the user is doing that and then describe what the user is trying to do.

Your answer must use <description> tags for the description process, while the user intention must be between <intention> tags."#.to_string()
}

/// Returns few-shot example messages for user intention detection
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
                text: Some("This application whose process name is \"dev.zed.Zed\" has the following title: \"loyca-ai - sql.rs\". What is the user trying to do?".to_string()),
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
The screenshot shows a Rust project inside Zed editor. The user has opened a file sql.rs within the src-tauri/src/sql directory. The code is setting up a SQLite database connection for a Tauri app. The implementation uses OnceCell<Mutex<Connection>> to create a thread-safe, lazily-initialized singleton database connection. The init function initializes the database: it checks if the connection is already set, retrieves the app's data directory, opens a SQLite database file (sqlite.db), sets up tables via setup_database, and stores the connection in the static DB. This suggests the user is working on integrating SQLite persistence in a Tauri desktop app, ensuring safe global access to the connection.
</description>
<intention>Implementing a thread-safe, lazily-initialized SQLite database connection for a Tauri desktop application in Rust using Zed editor.</intention>"#.to_string()),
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
                text: Some("This application whose process name is \"zen\" has the following title: \"Reddit - Zen Browser\". What is the user trying to do?".to_string()),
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
The screenshot shows a Reddit post featuring an image and text that humorously suggests something dramatic, like a fire or explosion, has occurred at a fast-food restaurant with the caption "Somebody beat the game." This type of content often goes viral on social media platforms due to its unexpected nature. Given the user's prolonged engagement with this application (Reddit), it is likely they are browsing and reading various posts for entertainment or information.
</description>
<intention>Browsing Reddit to engage with entertaining and possibly informative content.</intention>"#.to_string()),
            image_url: None,
        }],
    });

    Ok(messages)
}
