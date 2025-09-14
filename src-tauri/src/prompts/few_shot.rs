use tauri::AppHandle;

use crate::types::*;
use crate::utils;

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
