use crate::llm::model::{Function, Tool};
use once_cell::sync::Lazy;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

type ToolHandler = fn(Option<&Map<String, Value>>) -> Value;

#[derive(Clone)]
struct LocalTool {
    meta: Tool,
    handler: ToolHandler,
}

static LOCAL_TOOLS: Lazy<HashMap<&'static str, LocalTool>> = Lazy::new(|| {
    let hello_tool = LocalTool {
        meta: Tool {
            _type: "function".to_string(),
            function: Function {
                name: "local_hello_world".to_string(),
                description: "Returns a simple greeting to confirm the local tool pipeline."
                    .to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {},
                    "required": []
                }),
            },
        },
        handler: |_args| json!({ "message": "hello world" }),
    };

    let multiply_tool = LocalTool {
        meta: Tool {
            _type: "function".to_string(),
            function: Function {
                name: "local_multiply".to_string(),
                description: "Calculates the multiplication of two real numbers.".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "a": {
                            "type": "number",
                            "description": "The first number"
                        },
                        "b": {
                            "type": "number",
                            "description": "The second number"
                        }
                    },
                    "required": ["a", "b"]
                }),
            },
        },
        handler: |args| {
            if let Some(args) = args {
                if let (Some(a_val), Some(b_val)) = (args.get("a"), args.get("b")) {
                    if let (Some(a), Some(b)) = (a_val.as_f64(), b_val.as_f64()) {
                        return json!({ "result": a * b });
                    }
                }
            }
            json!({ "error": "Invalid arguments. Expected two numbers 'a' and 'b'." })
        },
    };

    HashMap::from([
        ("local_hello_world", hello_tool),
        ("local_multiply", multiply_tool),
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
}
