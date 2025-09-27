use crate::{
    constants::{self, EMBEDDING_SIZE},
    sql::{
        sql_errors::DataError,
        sql_types::{
            AppData, AppTransitionData, BanditStat, ChatMessage, GlobalConfig,
            UserIntentionHistory, WindowInfoData,
        },
    },
};
use chrono::{DateTime, TimeZone, Utc};
use once_cell::sync::OnceCell;
use rusqlite::{ffi::sqlite3_auto_extension, Connection};
use sqlite_vec::sqlite3_vec_init;
use std::fs;
use std::sync::Mutex;
use std::{collections::HashMap, path::Path};
use tauri::{App, Manager};
use zerocopy::IntoBytes;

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
            timestamp DATETIME DEFAULT CURRENT_TIMESTAMP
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

pub fn convert_date_str_to_utc(date_str: &str) -> Result<DateTime<Utc>, rusqlite::Error> {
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
/* Add a new app record to the database
 * Example: add_app(123, "Process")
 */
pub fn add_app(pid: u32, process_name: &str) -> Result<u32, DataError> {
    if pid == 0 {
        return Err(DataError::InvalidPid(0));
    }

    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO apps (pid, process_name, focus_time, cumulative_focus_time)
        VALUES (?1, ?2, ?3, ?4) ON CONFLICT(pid) DO NOTHING",
        rusqlite::params![pid, process_name, 1, 0],
    )?;

    let now = chrono::Utc::now();

    let latest_app = get_currently_focused_app(Some(&conn));
    match latest_app {
        Ok(prev_app) => {
            let prev_pid = prev_app.pid;
            let time_delta = (now - prev_app.updated_at).as_seconds_f64().round() as i64;
            if prev_pid == pid {
                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = focus_time + ?1,
                        cumulative_focus_time = cumulative_focus_time + ?1,
                        updated_at = datetime('now'),
                        is_focused = TRUE
                     WHERE pid = ?2",
                    rusqlite::params![time_delta, pid],
                )?;
            } else {
                // transition to new app

                conn.execute(
                    "
                    INSERT INTO app_transitions (from_pid, to_pid, duration_since_last)
                    VALUES (?1, ?2, ?3)",
                    rusqlite::params![prev_app.pid, pid, time_delta + &prev_app.focus_time],
                )?;

                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = 0,
                        cumulative_focus_time = cumulative_focus_time + ?1,
                        is_focused = FALSE
                     WHERE pid = ?2",
                    rusqlite::params![time_delta, &prev_app.pid],
                )?;

                conn.execute(
                    "UPDATE apps
                     SET
                        focus_time = 0,
                        updated_at = datetime('now'),
                        is_focused = TRUE
                     WHERE pid = ?1",
                    rusqlite::params![pid],
                )?;

                #[cfg(debug_assertions)]
                println!("Debug: Transition from {} to {}", prev_app.pid, pid);
            }
        }
        Err(_) => {
            // No previously focused app, this is the first app
            conn.execute(
                "UPDATE apps
                 SET
                    focus_time = 0,
                    updated_at = datetime('now'),
                    is_focused = TRUE
                 WHERE pid = ?1",
                rusqlite::params![pid],
            )?;
        }
    }

    Ok(pid)
}

/* Update the LLM summary for a given window ID
 */
pub fn insert_llm_window_info(window: WindowInfoData) -> Result<(), DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    let screenshot_data = crate::utils::compress_string(&window.screenshot_url).ok();

    conn.execute(
        "INSERT INTO windows_info (
            title,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            llm_category)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            &window.title,
            &window.app_pid,
            screenshot_data,
            &window.llm_description,
            &window.llm_keywords,
            &window.llm_category
        ],
    )?;

    let id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO windows_info_embeddings (window_id, description_embedding)
        VALUES (?1, ?2)",
        rusqlite::params![id, &window.description_embedding.as_bytes()],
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

    let mut stmt = conn.prepare("DELETE FROM windows_info WHERE created_at < ?1 RETURNING id")?;
    let deleted_window_ids: Vec<i64> = stmt
        .query_map(rusqlite::params![date_time_str], |row| row.get(0))?
        .collect::<Result<Vec<i64>, _>>()?;

    conn.execute(
        "DELETE FROM app_transitions WHERE created_at < ?",
        rusqlite::params![date_time_str],
    )?;

    // apps must be deleted after windows_info and app_transitions
    conn.execute(
        "DELETE FROM apps WHERE created_at < ?",
        rusqlite::params![date_time_str],
    )?;

    // Only proceed if there are IDs to delete
    if !deleted_window_ids.is_empty() {
        println!("Deleting a total of {} ids", deleted_window_ids.len());

        let placeholders = vec!["?"; deleted_window_ids.len()].join(",");
        let sql = format!(
            "DELETE FROM windows_info_embeddings WHERE window_id IN ({})",
            placeholders
        );
        conn.execute(&sql, rusqlite::params_from_iter(&deleted_window_ids))?;
    }

    Ok(())
}

/* Get WindowInfoData from a given window ID
 * Example: get_window_info_by_pid(123)
 */
pub fn get_window_info_by_pid(pid: u32, limit: u32) -> Result<Vec<WindowInfoData>, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            title,
            a.process_name,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            llm_category,
            a.focus_time,
            wi.created_at,
            wie.description_embedding
         FROM windows_info wi
         JOIN apps a ON wi.app_pid = a.pid
         LEFT JOIN windows_info_embeddings wie ON wi.id = wie.window_id
         WHERE app_pid = ?
         ORDER BY wi.created_at DESC
         LIMIT ?",
    )?;

    let window_info_data_iter = stmt.query_map([pid, limit], |row| {
        let created_at_str: String = row.get(8)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let screenshot_data: Option<Vec<u8>> = row.get(3)?;
        let screenshot_url: String = screenshot_data
            .as_ref()
            .and_then(|data| crate::utils::decompress_string(data).ok())
            .unwrap_or("".to_string());
        let description_embedding_raw: Vec<_> = row.get(9)?;
        let description_embedding = description_embedding_raw
            .iter()
            .map(|&e| e as f32)
            .collect();
        Ok(WindowInfoData {
            title: row.get(0)?,
            process_name: row.get(1)?,
            app_pid: row.get(2)?,
            screenshot_url,
            llm_description: row.get(4)?,
            llm_keywords: row.get(5)?,
            llm_category: row.get(6)?,
            focus_time: row.get(7)?,
            created_at,
            description_embedding,
        })
    })?;

    let mut window_info_data = Vec::new();
    for window_info in window_info_data_iter {
        window_info_data.push(window_info?);
    }

    Ok(window_info_data)
}

/// Get the currently focused app data.
pub fn get_currently_focused_app(conn: Option<&Connection>) -> Result<AppData, DataError> {
    let conn = match conn {
        Some(c) => c,
        None => {
            let conn_mutex = DB
                .get()
                .ok_or("Database has not been initialized.")
                .unwrap();
            &*conn_mutex.lock().unwrap()
        }
    };
    let mut stmt = conn.prepare(
        "SELECT
            pid,
            process_name,
            focus_time,
            cumulative_focus_time,
            llm_summary,
            created_at,
            updated_at
         FROM apps a
         WHERE is_focused = TRUE
         LIMIT 1",
    )?;

    let app_data = stmt.query_row([], |row| {
        let created_at_str: String = row.get(5)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let updated_at_str: String = row.get(6)?;
        let updated_at = convert_date_str_to_utc(&updated_at_str)?;
        Ok(AppData {
            pid: row.get(0)?,
            process_name: row.get(1)?,
            focus_time: row.get(2)?,
            cumulative_focus_time: row.get(3)?,
            llm_summary: row.get(4)?,
            created_at,
            updated_at,
        })
    })?;

    Ok(app_data)
}

/// Saves user intention history to database
pub fn save_user_intention_history(
    intention_data: &UserIntentionHistory,
) -> Result<i64, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO user_intention_history (
            llm_user_intention,
            llm_user_state,
            llm_keywords,
            created_at)
        VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            &intention_data.llm_user_intention,
            &intention_data.llm_user_state,
            &intention_data.llm_keywords,
            intention_data
                .created_at
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        ],
    )?;

    let id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO user_intention_embeddings (user_intention_id, user_intention_embedding)
        VALUES (?1, ?2)",
        rusqlite::params![id, &intention_data.user_intention_embedding.as_bytes()],
    )?;

    Ok(id)
}

/// Gets app transitions within a time window
pub fn get_transitions_in_time_window(
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
) -> Result<Vec<AppTransitionData>, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            from_pid,
            to_pid,
            duration_since_last,
            created_at
         FROM app_transitions
         WHERE created_at BETWEEN ?1 AND ?2
         ORDER BY created_at ASC",
    )?;

    let start_str = start_time.format("%Y-%m-%d %H:%M:%S").to_string();
    let end_str = end_time.format("%Y-%m-%d %H:%M:%S").to_string();

    let transitions_iter = stmt.query_map([start_str, end_str], |row| {
        let created_at_str: String = row.get(3)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        Ok(AppTransitionData {
            from_pid: row.get(0)?,
            to_pid: row.get(1)?,
            duration_since_last: row.get(2)?,
            created_at,
        })
    })?;

    let mut transitions = Vec::new();
    for transition in transitions_iter {
        transitions.push(transition?);
    }

    Ok(transitions)
}

/// Gets the most recent window info for a PID near a specific time
pub fn get_window_info_near_time(
    pid: u32,
    target_time: DateTime<Utc>,
    tolerance_minutes: i32,
) -> Result<WindowInfoData, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let start_time = target_time - chrono::Duration::minutes(tolerance_minutes as i64);
    let end_time = target_time + chrono::Duration::minutes(tolerance_minutes as i64);

    let mut stmt = conn.prepare(
        "SELECT
            title,
            a.process_name,
            app_pid,
            screenshot_data,
            llm_description,
            llm_keywords,
            llm_category,
            a.focus_time,
            wi.created_at,
            wie.description_embedding
         FROM windows_info wi
         JOIN apps a ON wi.app_pid = a.pid
         LEFT JOIN windows_info_embeddings wie ON wi.id = wie.window_id
         WHERE app_pid = ?1
         AND wi.created_at BETWEEN ?2 AND ?3
         ORDER BY wi.created_at DESC
         LIMIT 1",
    )?;

    let start_str = start_time.format("%Y-%m-%d %H:%M:%S").to_string();
    let end_str = end_time.format("%Y-%m-%d %H:%M:%S").to_string();

    let window_info = stmt.query_row([pid.to_string(), start_str, end_str], |row| {
        let created_at_str: String = row.get(8)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let screenshot_data: Option<Vec<u8>> = row.get(3)?;
        let screenshot_url: String = screenshot_data
            .as_ref()
            .and_then(|data| crate::utils::decompress_string(data).ok())
            .unwrap_or("".to_string());
        let description_embedding_raw: Vec<_> = row.get(9)?;
        let description_embedding = description_embedding_raw
            .iter()
            .map(|&e| e as f32)
            .collect();

        Ok(WindowInfoData {
            title: row.get(0)?,
            process_name: row.get(1)?,
            app_pid: row.get(2)?,
            screenshot_url,
            llm_description: row.get(4)?,
            llm_keywords: row.get(5)?,
            llm_category: row.get(6)?,
            focus_time: row.get(7)?,
            created_at,
            description_embedding,
        })
    })?;

    Ok(window_info)
}

/// Gets recent user intention history
pub fn get_recent_user_intentions(limit: u32) -> Result<Vec<UserIntentionHistory>, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            uih.id,
            llm_user_intention,
            llm_user_state,
            llm_keywords,
            uih.created_at,
            uie.user_intention_embedding
         FROM user_intention_history uih
         LEFT JOIN user_intention_embeddings uie ON uih.id = uie.user_intention_id
         ORDER BY uih.created_at DESC
         LIMIT ?",
    )?;

    let intentions_iter = stmt.query_map([limit], |row| {
        let created_at_str: String = row.get(4)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let user_intention_embedding_raw: Vec<_> = row.get(5)?;
        let user_intention_embedding = user_intention_embedding_raw
            .iter()
            .map(|&e| e as f32)
            .collect();
        Ok(UserIntentionHistory {
            id: Some(row.get(0)?),
            llm_user_intention: row.get(1)?,
            llm_user_state: row.get(2)?,
            llm_keywords: row.get(3)?,
            created_at,
            user_intention_embedding,
        })
    })?;

    let mut intentions = Vec::new();
    for intention in intentions_iter {
        intentions.push(intention?);
    }

    Ok(intentions)
}

/// Gets user intention by id
pub fn get_user_intention_by_id(id: i64) -> Result<UserIntentionHistory, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            uih.id,
            llm_user_intention,
            llm_user_state,
            llm_keywords,
            uih.created_at,
            uie.user_intention_embedding
         FROM user_intention_history uih
         LEFT JOIN user_intention_embeddings uie ON uih.id = uie.user_intention_id
         WHERE uih.id = ?
         LIMIT 1",
    )?;

    let intention = stmt.query_row([id], |row| {
        let created_at_str: String = row.get(4)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        let user_intention_embedding_raw: Vec<_> = row.get(5)?;
        let user_intention_embedding = user_intention_embedding_raw
            .iter()
            .map(|&e| e as f32)
            .collect();
        Ok(UserIntentionHistory {
            id: Some(row.get(0)?),
            llm_user_intention: row.get(1)?,
            llm_user_state: row.get(2)?,
            llm_keywords: row.get(3)?,
            created_at,
            user_intention_embedding,
        })
    })?;

    Ok(intention)
}

/* Insert a bandit stat
 */
pub fn insert_bandit_stat(bandit_stat: BanditStat) -> Result<i64, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO bandit_stats (
            user_state,
            reward,
            to_assist,
            user_action
        ) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            &bandit_stat.user_state,
            &bandit_stat.reward,
            &bandit_stat.to_assist,
            &bandit_stat.user_action,
        ],
    )?;

    let id = conn.last_insert_rowid();

    Ok(id)
}

/// Gets all bandit stats ordered by timestamp descending
pub fn get_all_bandit_stats() -> Result<Vec<BanditStat>, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            id,
            user_state,
            reward,
            to_assist,
            user_action,
            timestamp
         FROM bandit_stats
         ORDER BY timestamp DESC",
    )?;

    let stats_iter = stmt.query_map([], |row| {
        let created_at_str: String = row.get(5)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        Ok(BanditStat {
            id: Some(row.get(0)?),
            user_state: row.get(1)?,
            reward: row.get(2)?,
            to_assist: row.get(3)?,
            user_action: row.get(4)?,
            created_at,
        })
    })?;

    let mut stats = Vec::new();
    for stat in stats_iter {
        stats.push(stat?);
    }

    Ok(stats)
}

/// Deletes all bandit stats from the database
pub fn delete_all_bandit_stats() -> Result<(), DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute("DELETE FROM bandit_stats", [])?;

    Ok(())
}

/// Insert a new chat session
pub fn insert_chat_session(title: String) -> Result<i64, DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO chat_sessions (
            title
        ) VALUES (?1)",
        rusqlite::params![&title],
    )?;

    let id = conn.last_insert_rowid();

    Ok(id)
}

/// Inserts a new chat message into the database
pub fn insert_message(message: ChatMessage) -> Result<(), DataError> {
    let conn_mutex = DB
        .get()
        .ok_or("Database has not been initialized.")
        .unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "INSERT INTO chat_messages (
            session_id,
            role,
            content
        ) VALUES (?1, ?2, ?3)",
        rusqlite::params![&message.session_id, &message.role, &message.content],
    )?;
    Ok(())
}

/// Get messages by session id
pub fn get_messages_by_session_id(session_id: i64) -> Result<Vec<ChatMessage>, DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    let mut stmt = conn.prepare(
        "SELECT
            id,
            role,
            content,
            created_at
         FROM chat_messages
         WHERE session_id = ?
         ORDER BY created_at ASC",
    )?;

    let chat_messages = stmt.query_map([session_id], |row| {
        let created_at_str: String = row.get(3)?;
        let created_at = convert_date_str_to_utc(&created_at_str)?;
        Ok(ChatMessage {
            id: Some(row.get(0)?),
            session_id,
            role: row.get(1)?,
            content: row.get(2)?,
            created_at,
        })
    })?;

    let mut messages = Vec::new();
    for message in chat_messages {
        messages.push(message?);
    }

    Ok(messages)
}

/// Deletes messages by session id
pub fn delete_session_id(session_id: i64) -> Result<(), DataError> {
    let conn_mutex = DB.get().unwrap();
    let conn = conn_mutex.lock().unwrap();

    conn.execute(
        "DELETE FROM chat_messages WHERE session_id = ?",
        [session_id],
    )?;
    conn.execute("DELETE FROM chat_sessions WHERE id = ?", [session_id])?;

    Ok(())
}
