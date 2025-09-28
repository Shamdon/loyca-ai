use crate::sql::{convert_date_str_to_utc, error::DataError, model::MessageData, DB};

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
pub fn insert_message(message: MessageData) -> Result<(), DataError> {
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

    conn.execute(
        "UPDATE chat_sessions
         SET
            updated_at = datetime('now')
         WHERE id = ?1",
        rusqlite::params![message.session_id],
    )?;
    Ok(())
}

/// Get messages by session id
pub fn get_messages_by_session_id(session_id: i64) -> Result<Vec<MessageData>, DataError> {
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
        Ok(MessageData {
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
