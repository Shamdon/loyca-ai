use crate::types::ZeroShotClassificationResult;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::{oneshot, Mutex};
use uuid::Uuid;

// Store pending classification requests
type PendingRequests = Arc<Mutex<HashMap<String, oneshot::Sender<ZeroShotClassificationResult>>>>;

#[derive(Clone)]
pub struct ClassificationManager {
    pending_requests: PendingRequests,
}

impl ClassificationManager {
    pub fn new() -> Self {
        Self {
            pending_requests: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn request_and_wait(
        &self,
        app_handle: &AppHandle,
        text: String,
        labels: Vec<String>,
        is_loyca: bool,
    ) -> Result<ZeroShotClassificationResult, String> {
        if is_loyca {
            // return immediate result
            return Ok(ZeroShotClassificationResult {
                text,
                labels: vec!["loyca.ai".to_string()],
                scores: vec![1.0],
                error: None,
                index: 0,
            });
        }

        // Generate a unique ID for this request
        let request_id = Uuid::new_v4().to_string();

        // Create a oneshot channel for the response
        let (tx, rx) = oneshot::channel();

        // Store the sender in pending requests
        {
            let mut pending = self.pending_requests.lock().await;
            pending.insert(request_id.clone(), tx);
        }

        // Emit the event with the request ID
        let payload = serde_json::json!({
            "id": request_id,
            "text": text,
            "labels": labels
        });

        app_handle
            .emit("zero-shot-classification", payload)
            .map_err(|e| format!("Failed to emit zero_shot_classification event: {}", e))?;

        // Wait for the response
        match rx.await {
            Ok(result) => Ok(result),
            Err(_) => Err("Failed to receive classification result".to_string()),
        }
    }

    pub async fn handle_response(
        &self,
        id: String,
        result: ZeroShotClassificationResult,
    ) -> Result<(), String> {
        let mut pending = self.pending_requests.lock().await;
        if let Some(tx) = pending.remove(&id) {
            tx.send(result)
                .map_err(|_| "Failed to send result to waiting task".to_string())?;
        } else {
            return Err(format!("No pending request found for ID: {}", id));
        }
        Ok(())
    }
}

// Modified command to handle responses with IDs
#[tauri::command]
pub async fn zero_shot_classification(
    id: String,
    result: ZeroShotClassificationResult,
    state: tauri::State<'_, ClassificationManager>,
) -> Result<(), String> {
    println!("Zero-shot classification received for ID: {}", id);
    state.handle_response(id, result).await
}
