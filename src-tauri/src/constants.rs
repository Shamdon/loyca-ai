pub const DB_POOL_SIZE: usize = 5;

// LLM Related Constants
pub const VISION_MODEL_NAME: &str = "qwen/qwen2.5-vl-7b";
pub const CHAT_MODEL_NAME: &str = "gpt-oss-20b";
pub const VISION_BASE_URL: &str = "http://127.0.0.1:1234";
pub const CHAT_BASE_URL: &str = "http://127.0.0.1:1234";
pub const CONTEXT_WINDOW: usize = 10;

// Possible window labels
pub const WINDOW_LABELS: &[&str] = &[
    "code editor",
    "terminal",
    "document editor",
    "spreadsheets",
    "database tools",
    "email app",
    "chat/messaging",
    "video conferencing",
    "file manager",
    "music streaming",
    "video streaming",
    "social media",
    "online shopping",
    "research/browsing",
    "game",
    "other",
];

// Possible user states
pub const USER_STATES: &[&str] = &[
    "flowing",
    "struggling",
    "idle",
    "focused",
    "learning",
    "communicating",
    "entertaining",
];

// For image analysis
pub const SCREENSHOT_DELAY_SECONDS: u32 = 10;
pub const IMAGE_SIMILARITY_THRESHOLD: f64 = 0.8;
pub const AFK_IMAGE_SIMILARITY_THRESHOLD: f64 = 0.95;
pub const TIME_DIFFERENCE_THRESHOLD: f32 = 120.0;

// For user intention
pub const USER_INTENTION_DELAY_MINUTES: u32 = 15;
pub const JACCARD_SIMILARITY_THRESHOLD: f64 = 0.7;
pub const WINDOW_TIME_MINUTES: u32 = 60;

// Embeddings HF
pub const EMBEDDING_MODEL_ID: &str = "sentence-transformers/all-MiniLM-L6-v2";
pub const EMBEDDING_MODEL_REVISION: &str = "refs/pr/21";
pub const EMBEDDING_SIZE: usize = 384;
pub const MAX_ROWS: u32 = 10; // max rows in semantic search
pub const HOURS_AGO: u32 = 6; // semantic search

// Context Bandit Model name
pub const BANDIT_MODEL_PATH: &str = "context_bandit_model";
