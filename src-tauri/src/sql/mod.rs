pub mod error;
pub mod main;
pub mod model;
pub mod queries;
use chrono::{DateTime, TimeZone, Utc};

pub use main::{get_config, get_conn, init, set_config_value};

/// Converts a date string in SQLite Timestamp format to UTC DateTime.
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
