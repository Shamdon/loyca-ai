/**
 * These local tools are merged with MCP tools
 * It contains a implementation for semantic search, currently unused
 * TODO: Improve logic for semantic searchs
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
    meta: Tool,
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

pub async fn semantic_search_window_info(
    app_handle: &AppHandle,
    query: &str,
    hours_ago: u32,
) -> Result<Vec<WindowInfoData>, String> {
    match create_embedding_internal(app_handle, query.to_string(), true).await {
        Ok(query_embedding) => {
            sql::queries::search_window_info(query_embedding, MAX_ROWS, hours_ago)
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
        meta: Tool {
            _type: "function".to_string(),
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
        },
        handler: |args| {
            if let Some(args) = args {
                if let Some(query) = args.get("query").and_then(|v| v.as_str()) {
                    // Note: This is a placeholder return since we can't do async in sync handler
                    // The actual implementation need to be handled in the client
                    json!({
                        "message": format!("Semantic search requested for '{}'", query),
                    })
                } else {
                    json!({ "error": "Missing required 'query' parameter" })
                }
            } else {
                json!({ "error": "No arguments provided" })
            }
        },
    };

    let semantic_search_window_info_tool = LocalTool {
        meta: Tool {
            _type: "function".to_string(),
            function: Function {
                name: "semantic_search_window_info".to_string(),
                description: "Performs semantic search on window information.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "The search query to find similar window information"
                        },
                    },
                    "required": ["query"]
                }),
            },
        },
        handler: |args| {
            if let Some(args) = args {
                if let Some(query) = args.get("query").and_then(|v| v.as_str()) {
                    json!({
                        "message": format!("Semantic search requested for '{}'", query),
                    })
                } else {
                    json!({ "error": "Missing required 'query' parameter" })
                }
            } else {
                json!({ "error": "No arguments provided" })
            }
        },
    };

    let ocr_screenshot_tool = LocalTool {
        meta: Tool {
            _type: "function".to_string(),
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
        },
        handler: |args| {
            if let Some(args) = args {
                if let Some(screenshot_id) = args.get("screenshot_id").and_then(|v| v.as_u64()) {
                    json!({
                        "message": format!("OCR requested for '{}'", screenshot_id),
                    })
                } else {
                    json!({ "error": "Missing required 'screenshot_id' parameter" })
                }
            } else {
                json!({ "error": "No arguments provided" })
            }
        },
    };

    HashMap::from([
        // (
        //     "semantic_search_user_intention",
        //     semantic_search_user_intention_tool,
        // ),
        // (
        //     "semantic_search_window_info",
        //     semantic_search_window_info_tool,
        // ),
        ("ocr_screenshot", ocr_screenshot_tool),
    ])
});

pub struct LocalToolRegistry;

impl LocalToolRegistry {
    /// Returns the metadata for all locally registered tools.
    pub fn tools() -> Vec<Tool> {
        LOCAL_TOOLS.values().map(|tool| tool.meta.clone()).collect()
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
        if name == "semantic_search_user_intention" {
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
        } else if name == "semantic_search_window_info" {
            if let Some(args) = arguments {
                if let Some(query) = args.get("query").and_then(|v| v.as_str()) {
                    match semantic_search_window_info(app_handle, query, HOURS_AGO).await {
                        Ok(window_infos) => {
                            if window_infos.is_empty() {
                                return Some(json!({ "content": "No results found." }));
                            } else {
                                let to_return = window_infos
                                    .iter()
                                    .map(|info| {
                                        format!(
                                            "{} (category={}, id={}): {}",
                                            info.created_at,
                                            info.llm_category.clone(),
                                            info.window_id,
                                            info.llm_description.clone()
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
            Some(json!({ "error": "Invalid arguments for semantic_search_window_info" }))
        } else if name == "ocr_screenshot" {
            if let Some(args) = arguments {
                if let Some(screenshot_id) = args.get("screenshot_id").and_then(|v| v.as_u64()) {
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
        } else {
            None
        }
    }
}
