use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppData {
    pub pid: u32,
    pub focus_time: u32,
    pub cumulative_focus_time: u32,
    #[serde(default = "chrono::Utc::now")]
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[serde(default = "chrono::Utc::now")]
    pub updated_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub llm_summary: Option<String>,
    #[serde(default)]
    pub clf_label: Option<String>,
    #[serde(default)]
    pub clf_confidence: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WindowInfoData {
    pub app_pid: u32,
    pub title: String,
    pub process_name: String,
    pub focus_time: i64,
    pub screenshot_url: Option<String>,
    #[serde(default)]
    pub llm_description: Option<String>,
    #[serde(default)]
    pub llm_keywords: Option<String>,
    #[serde(default)]
    pub clf_label: Option<String>,
    #[serde(default)]
    pub clf_confidence: Option<f32>,
    #[serde(default = "chrono::Utc::now")]
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppTransitionData {
    pub from_pid: u32,
    pub to_pid: u32,
    pub duration_since_last: u32,
    #[serde(default = "chrono::Utc::now")]
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GlobalConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub provider: String,
    pub auto_screenshot: String,
    pub screenshot_delay: String,
}

impl GlobalConfig {
    pub fn valid_keys() -> &'static [&'static str] {
        &[
            "api_key",
            "base_url",
            "model",
            "provider",
            "auto_screenshot",
            "screenshot_delay",
        ]
    }
}
