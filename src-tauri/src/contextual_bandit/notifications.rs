use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::contextual_bandit::{context::UserAction, manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationResponse {
    pub id: String,
    pub action: String, // "accept", "reject", "omit"
    pub timestamp: i64,
}

/// Send a notification with a generated UUID
#[tauri::command]
pub async fn send_notification(app_handle: AppHandle) -> Result<String, String> {
    // Generate a unique UUID for this notification
    let notification_uuid = Uuid::new_v4().to_string();

    app_handle
        .emit("notification", &notification_uuid)
        .map_err(|e| format!("Failed to emit notification: {}", e))?;

    #[cfg(debug_assertions)]
    println!("Sent notification with UUID: {}", notification_uuid);

    Ok(notification_uuid)
}

/// Handle user response to notification
#[tauri::command]
pub async fn handle_notification_response(response: NotificationResponse) -> Result<(), String> {
    #[cfg(debug_assertions)]
    println!(
        "Received notification response: {} - {} at {}",
        response.id, response.action, response.timestamp
    );

    match manager::get_latest_bandit_context() {
        Some(context) => {
            match response.action.as_str() {
                "accept" => manager::train_bandit_agent(&context, 1, UserAction::Accept)?,
                "reject" => manager::train_bandit_agent(&context, 1, UserAction::Reject)?,
                "omit" => manager::train_bandit_agent(&context, 1, UserAction::Omit)?,
                _ => (),
            };
            manager::drop_latest_bandit_context();
        }
        None => (),
    };

    Ok(())
}
