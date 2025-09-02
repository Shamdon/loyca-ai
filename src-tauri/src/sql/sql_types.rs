use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WindowInfoData {
    pub title: String,
    pub process_name: String,
    pub pid: u32,
    pub screenshot_url: Option<String>,
    #[serde(default)]
    pub llm_description: Option<String>,
    #[serde(default)]
    pub llm_user_intention: Option<String>,
    #[serde(default = "chrono::Utc::now")]
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GlobalConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub provider: String,
}
