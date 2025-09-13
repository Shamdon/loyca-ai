use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct LLMRequest {
    pub stream: Option<bool>,
    pub model: Option<String>,
    pub messages: Vec<Message>,
}

#[derive(Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: Vec<Content>,
}

#[derive(Serialize, Deserialize)]
pub struct Content {
    #[serde(rename = "type")]
    pub content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<ImageUrl>,
}

#[derive(Serialize, Deserialize)]
pub struct ImageUrl {
    pub url: String,
}

#[derive(Serialize, Deserialize)]
pub struct ApiResponse {
    pub choices: Vec<Choice>,
}

#[derive(Serialize, Deserialize)]
pub struct Choice {
    pub message: ResponseMessage,
}

#[derive(Deserialize)]
pub struct StreamChunk {
    pub choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
pub struct StreamChoice {
    pub delta: StreamDelta,
}

#[derive(Deserialize)]
pub struct StreamDelta {
    pub content: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct ResponseMessage {
    pub content: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AvatarChatMessage {
    pub message: String,
    pub timestamp: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WindowProcessInfo {
    pub title: String,
    pub process_name: String,
    pub pid: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ZeroShotClassificationResult {
    pub text: String,
    pub labels: Vec<String>,
    pub scores: Vec<f32>,
    pub error: Option<String>,
    pub index: usize,
}
