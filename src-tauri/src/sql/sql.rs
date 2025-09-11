use crate::{
    constants,
    sql::sql_errors::DataError,
    sql::sql_types::{GlobalConfig, WindowInfoData},
};
use chrono::{DateTime, TimeZone, Utc};
use once_cell::sync::OnceCell;
use rusqlite::Connection;
use std::fs;
use std::sync::Mutex;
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

    // Open the connection to the SQLite database file.
    let conn = Connection::open(&db_path)?;

    // Set up the database schema (tables, etc.).
    setup_database(&conn)?;

    // Store the connection in our static variable for later use.
    // The `set` method will fail if it's already been set, which is fine.
    DB.set(Mutex::new(conn))?;

    Ok(())
}

fn setup_database(conn: &Connection) -> Result<(), DataError> {
    // enable foreign key support
    conn.execute("PRAGMA foreign_keys = ON", ())?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS apps (
            pid INTEGER PRIMARY KEY NOT NULL,
            focus_time INTEGER NOT NULL,
            cumulative_focus_time INTEGER NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            llm_summary TEXT,
            clf_label TEXT,
            clf_confidence REAL
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS windows_info (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            app_pid INTEGER NOT NULL,
            title TEXT NOT NULL,
            process_name TEXT NOT NULL,
            screenshot_data BLOB,
            llm_description TEXT,
            llm_keywords TEXT,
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

    Ok(())
}

pub fn get_config() -> Result<GlobalConfig, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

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

    let auto_screenshot = conn
        .query_row(
            "SELECT value FROM config WHERE key = 'auto_screenshot'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_default();

    let screenshot_delay = conn
        .query_row(
            "SELECT value FROM config WHERE key = 'screenshot_delay'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_default();

    Ok(GlobalConfig {
        api_key,
        base_url,
        model,
        provider,
        auto_screenshot,
        screenshot_delay,
    })
}

/// Set the value of a config key
pub fn set_config_value(key: &str, value: &str) -> Result<(), DataError> {
    // Validate that the key is a valid GlobalConfig attribute
    match key {
        "api_key" | "base_url" | "model" | "provider" | "auto_screenshot" | "screenshot_delay" => {}
        _ => {
            return Err(DataError::InvalidKey(format!(
                "Invalid config key '{}'. Valid keys are: api_key, base_url, model, provider, auto_screenshot, screenshot_delay",
                key
            )))
        }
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

fn convert_date_str_to_utc(date_str: &str) -> Result<DateTime<Utc>, rusqlite::Error> {
    // SQLite CURRENT_TIMESTAMP format is "YYYY-MM-DD HH:MM:SS"
    let created_at = if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str) {
        dt.with_timezone(&Utc)
    } else if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%d %H:%M:%S") {
        Utc.from_utc_datetime(&naive)
    } else {
        return Err(rusqlite::Error::InvalidColumnType(
            0,
            "created_at".to_string(),
            rusqlite::types::Type::Text,
        ));
    };

    Ok(created_at)
}

/// --- Public API Functions ---
/* Add a new window info record to the database
 * Example: add_window_info(WindowInfoData {
 *  title: "Title",
 *  process_name: "Process",
 *  pid: 123,
 *  screenshot_url: "path/to/screenshot.png"
 * })
 */
pub fn add_window_info(window: WindowInfoData) -> Result<i64, DataError> {
    if window.app_pid == 0 {
        return Err(DataError::InvalidPid(0));
    }

    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO apps (pid, focus_time, cumulative_focus_time)
        VALUES (?1, ?2, ?3) ON CONFLICT(pid) DO NOTHING",
        rusqlite::params![&window.app_pid, 0, 0],
    )?;

    let prev_window_info = get_latest_window_info(&conn);
    match prev_window_info {
        Ok(prev_window) => {
            let prev_pid = prev_window.app_pid;
            let time_delta = (window.created_at.timestamp_millis()
                - prev_window.created_at.timestamp_millis())
                / 1000;
            if prev_pid == window.app_pid {
                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = focus_time + ?1,
                        cumulative_focus_time = cumulative_focus_time + ?1,
                        updated_at = datetime('now')
                     WHERE pid = ?2",
                    rusqlite::params![time_delta, &window.app_pid],
                )?;
            } else {
                // transition to new app

                conn.execute(
                    "
                    INSERT INTO app_transitions (from_pid, to_pid, duration_since_last)
                    VALUES (?1, ?2, ?3)",
                    rusqlite::params![
                        prev_window.app_pid,
                        &window.app_pid,
                        time_delta + &prev_window.focus_time
                    ],
                )?;

                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = 0,
                        cumulative_focus_time = cumulative_focus_time + ?1,
                        updated_at = datetime('now')
                     WHERE pid = ?2",
                    rusqlite::params![time_delta, &prev_window.app_pid],
                )?;

                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = 0,
                        updated_at = datetime('now')
                     WHERE pid = ?1",
                    rusqlite::params![&window.app_pid],
                )?;

                #[cfg(debug_assertions)]
                println!(
                    "Transition from {} to {}",
                    prev_window.app_pid, window.app_pid
                );
            }
        }
        Err(_) => {}
    }

    let screenshot_data = window
        .screenshot_url
        .as_ref()
        .filter(|url| !url.is_empty())
        .and_then(|url| crate::utils::compress_string(url).ok());

    conn.execute(
        "INSERT INTO windows_info (title, process_name, app_pid, screenshot_data) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![&window.title, &window.process_name, &window.app_pid, &screenshot_data],
    )?;

    let id = conn.last_insert_rowid();
    Ok(id)
}

/* Update the LLM summary for a given window ID
 */
pub fn update_llm_window_info(
    id: i64,
    description: &str,
    keywords: &str,
    label: &str,
    label_confidence: f32,
) -> Result<(), DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "UPDATE windows_info SET llm_description = ?, llm_keywords = ? WHERE id = ?",
        rusqlite::params![description, keywords, id],
    )?;

    // we need the pid instead of the id
    conn.execute(
        "UPDATE apps SET clf_label = ?, clf_confidence = ?
        WHERE pid IN (SELECT pid FROM windows_info WHERE id = ? LIMIT 1)",
        rusqlite::params![label, label_confidence, id],
    )?;

    Ok(())
}

/* Delete all rows created before time seconds
 * Example: delete_windows_info_older_than(3600)
 */
pub fn delete_windows_info_older_than(seconds: i64) -> Result<(), DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    let date = Utc::now().timestamp() - seconds;
    let date_time = Utc.timestamp_opt(date as i64, 0).unwrap();
    let date_time_str = date_time.format("%Y-%m-%d %H:%M:%S").to_string();

    #[cfg(debug_assertions)]
    println!("Deleting windows info older than {}", date_time);

    conn.execute(
        "DELETE FROM windows_info WHERE created_at < ?",
        rusqlite::params![date_time_str],
    )?;

    conn.execute(
        "DELETE FROM app_transitions WHERE created_at < ?",
        rusqlite::params![date_time_str],
    )?;

    // apps must be deleted after windows_info and app_transitions
    conn.execute(
        "DELETE FROM apps WHERE created_at < ?",
        rusqlite::params![date_time_str],
    )?;

    Ok(())
}

/* Get WindowInfoData from a given window ID
 * Example: get_window_info_by_pid(123)
 */
pub fn get_window_info_by_pid(pid: u32) -> Result<Vec<WindowInfoData>, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            title,
            process_name,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            a.clf_label,
            a.clf_confidence,
            wi.created_at,
            a.focus_time
         FROM windows_info wi
         JOIN apps a ON wi.app_pid = a.pid
         WHERE app_pid = ?",
    )?;

    let window_info_data_iter = stmt.query_map([pid], |row| {
        let created_at_str: String = row.get(6)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let screenshot_data: Vec<u8> = row.get(3)?;
        let screenshot_url: String =
            crate::utils::decompress_string(&screenshot_data).unwrap_or("".to_string());
        Ok(WindowInfoData {
            title: row.get(0)?,
            process_name: row.get(1)?,
            app_pid: row.get(2)?,
            screenshot_url: Some(screenshot_url),
            llm_description: row.get(4)?,
            llm_keywords: row.get(5)?,
            clf_label: row.get(6)?,
            clf_confidence: row.get(7)?,
            created_at,
            focus_time: row.get(8)?,
        })
    })?;

    let mut window_info_data = Vec::new();
    for window_info in window_info_data_iter {
        window_info_data.push(window_info?);
    }

    Ok(window_info_data)
}

/* Get the latest n WindowInfoData entry with screenshots (most recently added)
 * Example: get_latest_n_window_info_with_screenshots(2)
 */
pub fn get_latest_n_window_info_with_screenshots(n: u32) -> Result<Vec<WindowInfoData>, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    #[cfg(debug_assertions)]
    println!("Fetching latest {} window info", n);

    let mut stmt = conn.prepare(
        "SELECT
            title,
            process_name,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            a.clf_label,
            a.clf_confidence,
            wi.created_at,
            a.focus_time
         FROM windows_info wi
         JOIN apps a ON wi.app_pid = a.pid
         WHERE wi.screenshot_data IS NOT NULL
         ORDER BY wi.created_at DESC LIMIT ?",
    )?;

    let window_info_data_iter = stmt.query_map([n], |row| {
        let created_at_str: String = row.get(8)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let screenshot_data: Vec<u8> = row.get(3)?;
        let screenshot_url: String =
            crate::utils::decompress_string(&screenshot_data).unwrap_or("".to_string());
        Ok(WindowInfoData {
            title: row.get(0)?,
            process_name: row.get(1)?,
            app_pid: row.get(2)?,
            screenshot_url: Some(screenshot_url),
            llm_description: row.get(4)?,
            llm_keywords: row.get(5)?,
            clf_label: row.get(6)?,
            clf_confidence: row.get(7)?,
            created_at,
            focus_time: row.get(9)?,
        })
    })?;

    let mut window_info_data = Vec::new();
    for window_info in window_info_data_iter {
        window_info_data.push(window_info?);
    }

    Ok(window_info_data)
}

pub fn get_latest_window_info(conn: &Connection) -> Result<WindowInfoData, DataError> {
    #[cfg(debug_assertions)]
    println!("Fetching latest window info");

    let mut stmt = conn.prepare(
        "SELECT
            title,
            process_name,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            a.clf_label,
            a.clf_confidence,
            wi.created_at,
            a.focus_time
         FROM windows_info wi
         JOIN apps a ON wi.app_pid = a.pid
         ORDER BY wi.created_at DESC LIMIT 1",
    )?;

    let window_info_data = stmt.query_row([], |row| {
        let created_at_str: String = row.get(8)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let screenshot_data: Vec<u8> = row.get(3)?;
        let screenshot_url: String =
            crate::utils::decompress_string(&screenshot_data).unwrap_or("".to_string());
        Ok(WindowInfoData {
            title: row.get(0)?,
            process_name: row.get(1)?,
            app_pid: row.get(2)?,
            screenshot_url: Some(screenshot_url),
            llm_description: row.get(4)?,
            llm_keywords: row.get(5)?,
            clf_label: row.get(6)?,
            clf_confidence: row.get(7)?,
            created_at,
            focus_time: row.get(9)?,
        })
    })?;

    Ok(window_info_data)
}
