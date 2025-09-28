use crate::{
    constants::{self, EMBEDDING_SIZE},
    sql::{error::DataError, model::GlobalConfig},
};
use once_cell::sync::OnceCell;
use rusqlite::{ffi::sqlite3_auto_extension, Connection};
use sqlite_vec::sqlite3_vec_init;
use std::fs;
use std::sync::Mutex;
use std::{collections::HashMap, path::Path};
use tauri::{App, Manager};

// A thread-safe, lazily-initialized database connection singleton.
pub static DB: OnceCell<Mutex<Connection>> = OnceCell::new();

pub fn init(app: &App) -> Result<(), DataError> {
    if DB.get().is_some() {
        return Ok(());
    }

    // Get the path to the app's data directory
    let app_data_dir = app.path().app_data_dir().unwrap();
    fs::create_dir_all(&app_data_dir).unwrap();

    let db_path = app_data_dir.join("sqlite.db");

    #[cfg(debug_assertions)]
    println!("Database path: {}", db_path.display());

    unsafe {
        sqlite3_auto_extension(Some(std::mem::transmute(sqlite3_vec_init as *const ())));
    }

    let conn = Connection::open(&db_path)?;

    setup_database(&conn, &app_data_dir)?;

    // Store the connection in our static variable for later use.
    // The `set` method will fail if it's already been set, which is fine.
    DB.set(Mutex::new(conn))?;

    Ok(())
}

fn setup_database(conn: &Connection, app_data_dir: &Path) -> Result<(), DataError> {
    // enable foreign key support
    conn.execute("PRAGMA foreign_keys = ON", ())?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS apps (
            pid INTEGER PRIMARY KEY NOT NULL,
            focus_time INTEGER NOT NULL,
            process_name TEXT NOT NULL,
            cumulative_focus_time INTEGER NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            llm_summary TEXT,
            is_focused BOOLEAN DEFAULT FALSE
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS windows_info (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            app_pid INTEGER NOT NULL,
            title TEXT NOT NULL,
            screenshot_data BLOB,
            llm_description TEXT,
            llm_keywords TEXT,
            llm_category TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (app_pid) REFERENCES apps(pid)
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS app_transitions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            from_pid INTEGER NOT NULL,
            to_pid INTEGER NOT NULL,
            duration_since_last INTEGER,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (from_pid) REFERENCES apps(pid),
            FOREIGN KEY (to_pid) REFERENCES apps(pid)
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS user_intention_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            llm_user_intention TEXT NOT NULL,
            llm_user_state TEXT NOT NULL,
            llm_keywords TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS user_intention_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            llm_user_intention TEXT NOT NULL,
            llm_user_state TEXT NOT NULL,
            llm_keywords TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )?;

    // Chat session and message history
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chat_sessions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS chat_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            session_id INTEGER NOT NULL,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (session_id) REFERENCES chat_sessions(id)
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS bandit_stats (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_state TEXT NOT NULL,
            reward REAL NOT NULL,
            to_assist BOOLEAN NOT NULL,
            user_action TEXT NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )?;

    // Create config key-value store table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        (),
    )?;

    // save app_path
    conn.execute(
        "INSERT OR REPLACE INTO config (key, value) VALUES (?1, ?2)",
        rusqlite::params!["app_path", app_data_dir.to_str()],
    )?;

    /* EMBEDDINGS SUPPORT
     * Note: There are no support for foreign keys in sqlite-vec
     * https://github.com/asg017/sqlite-vec/blob/a2dd24f27ec7e4a5743e58f5ab6835deea5db58d/site/features/vec0.md
     */

    // WINDOWS INFO EMBEDDINGS
    conn.execute(
        format!(
            "CREATE VIRTUAL TABLE IF NOT EXISTS windows_info_embeddings USING vec0(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            description_embedding float[{}],
            window_id INTEGER NOT NULL
            -- FOREIGN KEY (window_id) REFERENCES windows(id)
        )",
            EMBEDDING_SIZE
        )
        .as_str(),
        (),
    )?;

    // USER INTENTION EMBEDDINGS
    conn.execute(
        format!(
            "CREATE VIRTUAL TABLE IF NOT EXISTS user_intention_embeddings USING vec0(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_intention_embedding float[{}],
            user_intention_id INTEGER NOT NULL
        )",
            EMBEDDING_SIZE
        )
        .as_str(),
        (),
    )?;

    Ok(())
}

pub fn get_config() -> Result<GlobalConfig, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    // Get all config values in a single query
    let mut stmt = conn.prepare("SELECT key, value FROM config")?;
    let config_iter = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;

    let mut config_map: HashMap<String, String> = HashMap::new();
    for item in config_iter {
        let (key, value) = item?;
        config_map.insert(key, value);
    }

    let get_value =
        |key: &str, default: String| -> String { config_map.get(key).cloned().unwrap_or(default) };

    Ok(GlobalConfig {
        api_key: get_value("api_key", String::new()),
        base_url: get_value("base_url", constants::BASE_URL.to_string()),
        model: get_value("model", constants::MODEL_NAME.to_string()),
        enable_background_tasks: get_value("enable_background_tasks", String::new()),
        screenshot_delay: get_value("screenshot_delay", String::new()),
        user_intention_delay: get_value("user_intention_delay", String::new()),
        app_path: get_value("app_path", String::new()),
    })
}

/// Set the value of a config key
pub fn set_config_value(key: &str, value: &str) -> Result<(), DataError> {
    let valid_keys = GlobalConfig::valid_keys();

    if !valid_keys.contains(&key) {
        return Err(DataError::InvalidKey(format!(
            "Invalid config key '{}'. Valid keys are: {}",
            key,
            valid_keys.join(", ")
        )));
    }

    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT OR REPLACE INTO config (key, value) VALUES (?1, ?2)",
        rusqlite::params![key, value],
    )?;

    Ok(())
}
