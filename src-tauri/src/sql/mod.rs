pub mod sql;
pub mod sql_types;

use chrono::{TimeZone, Utc};
use sql::{init as sql_init, DB};
use tauri::App;

pub fn init(app: &App) -> Result<(), String> {
    sql_init(app)
}

// --- Public API Functions ---
/* Add a new window info record to the database
 * Example: add_window_info(WindowInfoData { title: "Title", process_name: "Process", pid: 123, screenshot_path: "path/to/screenshot.png" })
 */
pub fn add_window_info(window: sql_types::WindowInfoData) -> Result<String, String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO windows_info (title, process_name, pid, screenshot_path) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![&window.title, &window.process_name, &window.pid, &window.screenshot_path],
    )
    .map_err(|e| e.to_string())?;

    let id = conn.last_insert_rowid();
    Ok(id.to_string())
}

/* Update the LLM summary for a given window ID
 * Example: update_llm_summary(123, "New summary")
 */
pub fn update_llm_summary(id: i64, summary: &str) -> Result<(), String> {
    let conn_mutex = DB.get().ok_or("Database has not been initialized.")?;
    let conn = conn_mutex.lock().map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE windows_info SET summary = ? WHERE id = ?",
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
        rusqlite::params![date_time.to_string()],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}
