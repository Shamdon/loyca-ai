use crate::sql;
use crate::types::*;

fn get_system_prompt() -> String {
    r#"You are an AI assistant which main goal is to describe what the user is doing based on computer screenshots. For each screenshot, think deeply why the user is doing that and then describe what the user is trying to do.

Your answer must use <description> tags for the description process, while the user intention must be between <intention> tags."#.to_string()
}

pub fn get_history_messages(pid: u32) -> Result<Vec<Message>, String> {
    let window_info_vec = sql::get_window_info_by_pid(pid)?;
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

    // only last 2 windows
    window_info_vec.iter().rev().take(2).for_each(|w| {
        // Only process windows that have both llm_user_intention and screenshot_url
        if let (
            Some(llm_description),
            Some(llm_user_intention),
            Some(screenshot_url)
        ) = (&w.llm_description, &w.llm_user_intention, &w.screenshot_url) {
            messages.push(Message {
                role: "user".to_string(),
                content: vec![
                    Content {
                        content_type: "text".to_string(),
                        text: Some(format!("What is the user trying to do? The application has the following title \"{}\"", w.title)),
                        image_url: None,
                    },
                    Content {
                        content_type: "image_url".to_string(),
                        text: None,
                        image_url: Some(ImageUrl {
                            url: screenshot_url.clone(),
                        }),
                    },
                ],
            });

            messages.push(Message {
                role: "assistant".to_string(),
                content: vec![Content {
                    content_type: "text".to_string(),
                    text: Some(format!("<description>\n{}\n</description>\n<intention>{}</intention>", llm_description, llm_user_intention)),
                    image_url: None,
                }],
            });
        }
    });

    Ok(messages)
}
