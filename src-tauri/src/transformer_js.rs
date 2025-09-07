use crate::types::ZeroShotClassificationResult;
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn zero_shot_classification(result: ZeroShotClassificationResult) -> Result<(), String> {
    println!("Zero-shot classification received:");
    println!("Result: {:?}", result);
    Ok(())
}

pub async fn emit_zero_shot_classification(
    app_handle: &AppHandle,
    text: String,
    labels: Vec<String>,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "text": text,
        "labels": labels
    });
    app_handle
        .emit("zero_shot_classification", payload)
        .map_err(|e| format!("Failed to emit zero_shot_classification event: {}", e))?;
    Ok(())
}
