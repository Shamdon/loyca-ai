/**
 * These local tools are merged with MCP tools
 * It contains a implementation for semantic search, currently unused
 * TODO: Improve logic for semantic searches
 */
use crate::{
    constants::{HOURS_AGO, MAX_ROWS},
    embedding::create_embedding_internal,
    llm::model::{Function, Tool},
    ocr,
    sql::{
        self,
        model::{UserIntentionHistory, WindowInfoData},
    },
};
use once_cell::sync::Lazy;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;

type ToolHandler = fn(Option<&Map<String, Value>>) -> Value;

#[derive(Clone)]
#[allow(dead_code)]
struct LocalTool {
    function: Function,
    handler: ToolHandler,
}

pub async fn semantic_search_user_intention(
    app_handle: &AppHandle,
    query: &str,
    hours_ago: u32,
) -> Result<Vec<UserIntentionHistory>, String> {
    match create_embedding_internal(app_handle, query.to_string(), true).await {
        Ok(query_embedding) => {
            sql::queries::search_user_intentions(query_embedding, MAX_ROWS, hours_ago)
                .map_err(|err| format!("Error searching user intentions: {}", err))
        }
        Err(err) => {
            #[cfg(debug_assertions)]
            println!(
                "Error creating embedding for user intention search: {}",
                err
            );
            Err(err.to_string())
        }
    }
}

pub async fn semantic_search_screenshots(
    app_handle: &AppHandle,
    query: &str,
    hours_ago: u32,
) -> Result<HashMap<String, Vec<WindowInfoData>>, String> {
    match create_embedding_internal(app_handle, query.to_string(), true).await {
        Ok(query_embedding) => {
            sql::queries::search_window_info_by_process_name(query_embedding, MAX_ROWS, hours_ago)
                .map_err(|err| format!("Error searching window info: {}", err))
        }

        Err(err) => {
            #[cfg(debug_assertions)]
            println!("Error creating embedding for window info search: {}", err);
            Err(err.to_string())
        }
    }
}

pub async fn get_ocr(app_handle: &AppHandle, screenshot_id: u32) -> Result<String, String> {
    match sql::queries::get_screenshot_url(screenshot_id) {
        Ok(screenshot_url) => {
            if let Ok(ocr_response) =
                ocr::process_image_from_url(app_handle.clone(), screenshot_url).await
            {
                Ok(ocr_response.lines.join("\n"))
            } else {
                Err("Error processing image".to_string())
            }
        }
        Err(err) => Err(format!("Error getting screenshot URL: {}", err)),
    }
}

#[allow(dead_code)]
#[allow(unused_variables)]
static LOCAL_TOOLS: Lazy<HashMap<&'static str, LocalTool>> = Lazy::new(|| {
    let semantic_search_user_intention_tool = LocalTool {
        function: Function {
            name: "semantic_search_user_intention".to_string(),
            description: "Performs semantic search on user intentions.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query to find similar user intentions"
                    },
                },
                "required": ["query"]
            }),
        },
        // We handle this with try_async_call instead
        handler: |args| Value::Null,
    };

    let semantic_search_screenshots_tool = LocalTool {
        function: Function {
            name: "semantic_search_screenshots".to_string(),
            description: "Performs semantic search on screenshots descriptions.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search query to find similar screenshots descriptions"
                    },
                },
                "required": ["query"]
            }),
        },
        // We handle this with try_async_call instead
        handler: |args| Value::Null,
    };

    let ocr_screenshot_tool = LocalTool {
        function: Function {
            name: "ocr_screenshot".to_string(),
            description: "Performs OCR on an screenshot using the provided screenshot ID."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "screenshot_id": {
                        "type": "number",
                        "description": "The ID of the screenshot to perform OCR on."
                    },
                },
                "required": ["screenshot_id"]
            }),
        },

        // We handle this with try_async_call instead
        handler: |args| Value::Null,
    };

    HashMap::from([
        // (
        //     "semantic_search_user_intention",
        //     semantic_search_user_intention_tool,
        // ),
        (
            "semantic_search_screenshots",
            semantic_search_screenshots_tool,
        ),
        ("ocr_screenshot", ocr_screenshot_tool),
    ])
});

pub struct LocalToolRegistry;

impl LocalToolRegistry {
    /// Returns the metadata for all locally registered tools.
    pub fn tools() -> Vec<Tool> {
        LOCAL_TOOLS
            .values()
            .map(|tool| Tool {
                _type: "function".to_string(),
                function: tool.function.clone(),
            })
            .collect()
    }

    /// Puts local tools ahead of MCP tools, ensuring locals override name collisions.
    pub fn merge_with_mcp(mcp_tools: Option<Vec<Tool>>) -> Vec<Tool> {
        let mut combined = Self::tools();
        let mut known_names: HashSet<String> = combined
            .iter()
            .map(|tool| tool.function.name.clone())
            .collect();

        if let Some(mcp_tools) = mcp_tools {
            for tool in mcp_tools {
                if known_names.insert(tool.function.name.clone()) {
                    combined.push(tool);
                }
            }
        }

        combined
    }

    /// Attempts to execute a local tool by name.
    pub fn try_call(name: &str, arguments: Option<&Map<String, Value>>) -> Option<Value> {
        LOCAL_TOOLS
            .get(name)
            .map(|entry| (entry.handler)(arguments))
    }

    /// Attempts to execute an async local tool by name.
    pub async fn try_call_async(
        name: &str,
        arguments: Option<&Map<String, Value>>,
        app_handle: &AppHandle,
    ) -> Option<Value> {
        match name {
            "semantic_search_user_intention" => {
                if let Some(args) = arguments {
                    if let Some(query) = args.get("query").and_then(|v| v.as_str()) {
                        match semantic_search_user_intention(app_handle, query, HOURS_AGO).await {
                            Ok(user_intentions) => {
                                if user_intentions.is_empty() {
                                    return Some(json!({ "content": "No results found." }));
                                } else {
                                    let to_return = user_intentions
                                        .iter()
                                        .map(|info| {
                                            format!(
                                                "{} (user state={}): {}",
                                                info.created_at,
                                                info.llm_user_state,
                                                info.llm_user_intention
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n\n");
                                    return Some(
                                        json!({ "content": serde_json::to_string_pretty(&to_return).unwrap() }),
                                    );
                                }
                            }
                            Err(err) => return Some(json!({ "error": err })),
                        }
                    }
                }
                Some(json!({ "error": "Invalid arguments for semantic_search_user_intention" }))
            }
            "semantic_search_screenshots" => {
                if let Some(args) = arguments {
                    if let Some(query) = args.get("query").and_then(|v| v.as_str()) {
                        match semantic_search_screenshots(app_handle, query, HOURS_AGO).await {
                            Ok(process_window_infos) => {
                                if process_window_infos.is_empty() {
                                    return Some(json!({ "content": "No results found." }));
                                } else {
                                    let mut to_return = Vec::new();
                                    let now = chrono::Utc::now();
                                    for (process_name, window_infos) in process_window_infos {
                                        let context = window_infos
                                            .iter()
                                            .map(|info| {
                                                let minutes_ago =
                                                    (now - info.created_at).num_minutes();
                                                format!(
                                                    "{} minutes ago (category={}, id={}): {}",
                                                    minutes_ago,
                                                    info.llm_category.clone(),
                                                    info.window_id,
                                                    info.llm_description.clone()
                                                )
                                            })
                                            .collect::<Vec<_>>()
                                            .join("\n");
                                        to_return.push(format!(
                                            "<process={}>\n{}\n</process>",
                                            process_name, context
                                        ));
                                    }
                                    return Some(
                                        json!({ "content": serde_json::to_string_pretty(&to_return).unwrap() }),
                                    );
                                }
                            }
                            Err(err) => return Some(json!({ "error": err })),
                        }
                    }
                }
                Some(json!({ "error": "Invalid arguments for semantic_search_window_info" }))
            }
            "ocr_screenshot" => {
                if let Some(args) = arguments {
                    if let Some(screenshot_id) = args.get("screenshot_id").and_then(|v| v.as_u64())
                    {
                        match get_ocr(app_handle, screenshot_id as u32).await {
                            Ok(ocr_response) => {
                                if ocr_response.is_empty() {
                                    return Some(json!({ "content": "No results found." }));
                                } else {
                                    return Some(json!({ "content": ocr_response }));
                                }
                            }
                            Err(err) => return Some(json!({ "error": err })),
                        }
                    }
                }
                Some(json!({ "error": "Invalid arguments for screenshot_id" }))
            }
            _ => None,
        }
    }
}

#[tauri::command]
pub async fn semantic_search_window_info(
    app_handle: AppHandle,
    query: &str,
    hours_ago: u32,
) -> Result<Vec<WindowInfoData>, String> {
    match create_embedding_internal(&app_handle, query.to_string(), true).await {
        Ok(query_embedding) => {
            sql::queries::search_window_info(query_embedding, MAX_ROWS, hours_ago)
                .map_err(|err| format!("Error searching user intentions: {}", err))
        }
        Err(err) => {
            #[cfg(debug_assertions)]
            println!(
                "Error creating embedding for user intention search: {}",
                err
            );
            Err(err.to_string())
        }
    }
}
