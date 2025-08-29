use crate::{
    constants,
    sql::sql_types::{GlobalConfig, WindowInfoData},
};
use chrono::{DateTime, TimeZone, Utc};
use once_cell::sync::OnceCell;
use rusqlite::Connection;
use std::sync::Mutex;
use tauri::{App, Manager};

// A thread-safe, lazily-initialized database connection singleton.
pub static DB: OnceCell<Mutex<Connection>> = OnceCell::new();

pub fn init(app: &App) -> Result<(), String> {
    if DB.get().is_some() {
        return Ok(());
    }

    // Get the path to the app's data directory
    let app_data_dir = app.path().app_data_dir().unwrap();
    let db_path = app_data_dir.join("sqlite.db");

    #[cfg(debug_assertions)]
    println!("Database path: {}", db_path.display());

    // Open the connection to the SQLite database file.
    let conn = Connection::open(&db_path).map_err(|e| format!("Failed to open database: {}", e))?;

    // Set up the database schema (tables, etc.).
    setup_database(&conn)?;

    // Store the connection in our static variable for later use.
    // The `set` method will fail if it's already been set, which is fine.
    DB.set(Mutex::new(conn))
        .map_err(|_| "Failed to set the database connection.".to_string())?;

    Ok(())
}

fn setup_database(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS windows_info (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            process_name TEXT NOT NULL,
            pid INTEGER NOT NULL,
            screenshot_path TEXT,
            llm_summary TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )
    .map_err(|e| e.to_string())?;

    // Create config key-value store table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
        (),
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

pub fn get_config() -> Result<GlobalConfig, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    let api_key = conn
        .query_row(
            "SELECT value FROM config WHERE key = 'api_key'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_default();

    let base_url = conn
        .query_row(
            "SELECT value FROM config WHERE key = 'base_url'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or(constants::BASE_URL.to_string());

    let model = conn
        .query_row("SELECT value FROM config WHERE key = 'model'", [], |row| {
            row.get::<_, String>(0)
        })
        .unwrap_or(constants::MODEL_NAME.to_string());

    let provider = conn
        .query_row(
            "SELECT value FROM config WHERE key = 'provider'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_default();

    Ok(GlobalConfig {
        api_key,
        base_url,
        model,
        provider,
    })
}

/// Set the value of a config key
pub fn set_config_value(key: &str, value: &str) -> Result<(), String> {
    // Validate that the key is a valid GlobalConfig attribute
    match key {
        "api_key" | "base_url" | "model" | "provider" => {}
        _ => {
            return Err(format!(
                "Invalid config key '{}'. Valid keys are: api_key, base_url, model, provider",
                key
            ))
        }
    }

    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT OR REPLACE INTO config (key, value) VALUES (?1, ?2)",
        rusqlite::params![key, value],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

fn convert_date_str_to_utc(date_str: &str) -> Result<DateTime<Utc>, String> {
    // SQLite CURRENT_TIMESTAMP format is "YYYY-MM-DD HH:MM:SS"
    let created_at = if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str) {
        dt.with_timezone(&Utc)
    } else if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%d %H:%M:%S") {
        Utc.from_utc_datetime(&naive)
    } else {
        return Err(format!("Invalid date format: {}", date_str));
    };

    Ok(created_at)
}

/// --- Public API Functions ---
/* Add a new window info record to the database
 * Example: add_window_info(WindowInfoData { title: "Title", process_name: "Process", pid: 123, screenshot_path: "path/to/screenshot.png" })
 */
pub fn add_window_info(window: WindowInfoData) -> Result<i64, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO windows_info (title, process_name, pid, screenshot_path) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![&window.title, &window.process_name, &window.pid, &window.screenshot_path],
    )
    .map_err(|e| format!("Failed to add window info: {}", e))?;

    let id = conn.last_insert_rowid();
    Ok(id)
}

/* Update the LLM summary for a given window ID
 * Example: update_llm_summary(123, "New summary")
 */
pub fn update_llm_summary(id: i64, summary: &str) -> Result<(), String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE windows_info SET llm_summary = ? WHERE id = ?",
        rusqlite::params![summary, id],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

/* Delete all rows created before time seconds
 * Example: delete_windows_info_older_than(3600)
 */
pub fn delete_windows_info_older_than(seconds: i64) -> Result<(), String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    let date = Utc::now().timestamp() - seconds;
    let date_time = Utc.timestamp_opt(date as i64, 0).unwrap();

    #[cfg(debug_assertions)]
    println!("Deleting windows info older than {}", date_time);

    conn.execute(
        "DELETE FROM windows_info WHERE created_at < ?",
        rusqlite::params![date_time.format("%Y-%m-%d %H:%M:%S").to_string()],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

/* Get WindowInfoData from a given window ID
 * Example: get_window_info_by_id(123)
 */
pub fn get_window_info_by_id(id: i64) -> Result<WindowInfoData, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn
         .prepare("SELECT title, process_name, pid, screenshot_path, llm_summary, created_at FROM windows_info WHERE id = ?")
         .map_err(|e| e.to_string())?;

    let window_info_data: WindowInfoData = stmt
        .query_row([id], |row| {
            let created_at_str: String = row.get(5)?;
            let created_at = convert_date_str_to_utc(&created_at_str);
            match created_at {
                Ok(dt) => Ok(WindowInfoData {
                    title: row.get(0)?,
                    process_name: row.get(1)?,
                    pid: row.get(2)?,
                    screenshot_path: row.get(3)?,
                    llm_summary: row.get(4)?,
                    created_at: dt,
                }),
                Err(_) => Err(rusqlite::Error::InvalidColumnType(
                    5,
                    "created_at".to_string(),
                    rusqlite::types::Type::Text,
                )),
            }
        })
        .map_err(|e| e.to_string())?;

    Ok(window_info_data)
}

/* Get WindowInfoData from a given window ID
 * Example: get_window_info_by_pid(123)
 */
pub fn get_window_info_by_pid(pid: i64) -> Result<Vec<WindowInfoData>, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn
         .prepare("SELECT title, process_name, pid, screenshot_path, llm_summary, created_at FROM windows_info WHERE pid = ?")
         .map_err(|e| e.to_string())?;

    let window_info_data_iter = stmt
        .query_map([pid], |row| {
            let created_at_str: String = row.get(5)?;
            let created_at = convert_date_str_to_utc(&created_at_str);
            match created_at {
                Ok(dt) => Ok(WindowInfoData {
                    title: row.get(0)?,
                    process_name: row.get(1)?,
                    pid: row.get(2)?,
                    screenshot_path: row.get(3)?,
                    llm_summary: row.get(4)?,
                    created_at: dt,
                }),
                Err(_) => Err(rusqlite::Error::InvalidColumnType(
                    5,
                    "created_at".to_string(),
                    rusqlite::types::Type::Text,
                )),
            }
        })
        .map_err(|e| e.to_string())?;

    let mut window_info_data = Vec::new();
    for window_info in window_info_data_iter {
        window_info_data.push(window_info.map_err(|e| e.to_string())?);
    }

    Ok(window_info_data)
}

/* Get the latest WindowInfoData entry (most recently added)
 * Example: get_latest_window_info()
 */
pub fn get_latest_window_info() -> Result<WindowInfoData, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare("SELECT title, process_name, pid, screenshot_path, llm_summary, created_at FROM windows_info ORDER BY created_at DESC LIMIT 1")
        .map_err(|e| e.to_string())?;

    let window_info_data: WindowInfoData = stmt
        .query_row([], |row| {
            let created_at_str: String = row.get(5)?;
            let created_at = convert_date_str_to_utc(&created_at_str);
            match created_at {
                Ok(dt) => Ok(WindowInfoData {
                    title: row.get(0)?,
                    process_name: row.get(1)?,
                    pid: row.get(2)?,
                    screenshot_path: row.get(3)?,
                    llm_summary: row.get(4)?,
                    created_at: dt,
                }),
                Err(_) => Err(rusqlite::Error::InvalidColumnType(
                    5,
                    "created_at".to_string(),
                    rusqlite::types::Type::Text,
                )),
            }
        })
        .map_err(|e| {
            if e.to_string().contains("no rows returned") {
                "No window info entries found in database".to_string()
            } else {
                e.to_string()
            }
        })?;

    Ok(window_info_data)
}
