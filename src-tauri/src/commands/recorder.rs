use crate::error::AppResult;
use crate::models::MonitorCapabilities;
use crate::recorder::RecorderStatus;
use crate::AppState;
use tauri::State;

#[tauri::command]
pub async fn recorder_start(state: State<'_, AppState>) -> AppResult<RecorderStatus> {
    state.recorder.start().await?;
    Ok(state.recorder.status().await)
}

#[tauri::command]
pub async fn recorder_pause(state: State<'_, AppState>) -> AppResult<RecorderStatus> {
    state.recorder.pause().await?;
    Ok(state.recorder.status().await)
}

#[tauri::command]
pub async fn recorder_resume(state: State<'_, AppState>) -> AppResult<RecorderStatus> {
    state.recorder.resume().await?;
    Ok(state.recorder.status().await)
}

#[tauri::command]
pub async fn recorder_stop(state: State<'_, AppState>) -> AppResult<RecorderStatus> {
    state.recorder.stop().await?;
    Ok(state.recorder.status().await)
}

#[tauri::command]
pub async fn recorder_status(state: State<'_, AppState>) -> AppResult<RecorderStatus> {
    Ok(state.recorder.status().await)
}

#[tauri::command]
pub async fn recorder_capabilities(state: State<'_, AppState>) -> AppResult<MonitorCapabilities> {
    Ok(state.recorder.capabilities().await)
}
