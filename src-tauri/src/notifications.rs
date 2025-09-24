use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::task::JoinHandle;

// Task handle storage for notification service
static NOTIFICATION_TASK_HANDLE: Lazy<Arc<Mutex<Option<JoinHandle<()>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(None)));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationData {
    pub id: String,
    pub title: String,
    pub message: String,
    pub timestamp: i64,
    pub notification_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationResponse {
    pub id: String,
    pub action: String, // "accept", "reject", "omit"
    pub timestamp: i64,
}

/// Start the notification service that emits notifications every 15 seconds
#[tauri::command]
pub async fn start_notification_service(app_handle: AppHandle) -> Result<String, String> {
    // Stop any existing service first
    stop_notification_service().await?;

    let app_handle_clone = app_handle.clone();

    let handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(15));

        // Skip the first immediate tick
        interval.tick().await;

        loop {
            interval.tick().await;

            let notification_data = NotificationData {
                id: uuid::Uuid::new_v4().to_string(),
                title: "System Update".to_string(),
                message: get_random_notification_message(),
                timestamp: chrono::Utc::now().timestamp(),
                notification_type: "info".to_string(),
            };

            if let Err(e) = app_handle_clone.emit("notification", &notification_data) {
                #[cfg(debug_assertions)]
                eprintln!("Failed to emit notification: {}", e);
            } else {
                #[cfg(debug_assertions)]
                println!("Emitted notification: {}", notification_data.id);
            }
        }
    });

    // Store the handle
    let mut task_handle = NOTIFICATION_TASK_HANDLE.lock().unwrap();
    *task_handle = Some(handle);

    #[cfg(debug_assertions)]
    println!("Started notification service with 15-second intervals");

    Ok("Notification service started successfully".to_string())
}

/// Stop the notification service
#[tauri::command]
pub async fn stop_notification_service() -> Result<String, String> {
    let mut task_handle = NOTIFICATION_TASK_HANDLE.lock().unwrap();
    if let Some(handle) = task_handle.take() {
        handle.abort();
        #[cfg(debug_assertions)]
        println!("Stopped notification service");
        Ok("Notification service stopped".to_string())
    } else {
        Ok("Notification service was not running".to_string())
    }
}

/// Handle user response to notification
#[tauri::command]
pub async fn handle_notification_response(
    response: NotificationResponse,
) -> Result<String, String> {
    #[cfg(debug_assertions)]
    println!(
        "Received notification response: {} - {} at {}",
        response.id, response.action, response.timestamp
    );

    // Here you could store the response in a database or process it further
    // For now, we'll just log it and return success

    match response.action.as_str() {
        "accept" => Ok(format!("Notification {} accepted", response.id)),
        "reject" => Ok(format!("Notification {} rejected", response.id)),
        "omit" => Ok(format!("Notification {} omitted", response.id)),
        _ => Err(format!("Invalid action: {}", response.action)),
    }
}

/// Generate random notification messages for demo purposes
fn get_random_notification_message() -> String {
    let messages = vec![
        "Your system is running optimally",
        "New insights are available",
        "AI analysis completed",
        "Background tasks updated",
        "System health check complete",
        "New recommendations ready",
        "Performance metrics updated",
        "User behavior patterns detected",
        "Optimization suggestions available",
        "System synchronization complete",
    ];

    let index = chrono::Utc::now().timestamp() as usize % messages.len();
    messages[index].to_string()
}
