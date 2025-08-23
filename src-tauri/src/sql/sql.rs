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
    Ok(())
}
