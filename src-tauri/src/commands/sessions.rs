use crate::error::AppResult;
use crate::models::{Page, SessionRow};
use crate::repository::require_row;
use crate::session;
use crate::AppState;
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub async fn list_sessions(
    state: State<'_, AppState>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Page<SessionRow>> {
    let offset = offset.unwrap_or(0).max(0);
    let limit = limit.unwrap_or(100).clamp(1, 1000);
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT id, started_at, ended_at, status, source, name, category, classification, confidence, excluded \
         FROM sessions ORDER BY started_at DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(state.db.pool())
    .await?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sessions")
        .fetch_one(state.db.pool())
        .await?;
    Ok(Page::new(rows, total.0, offset, limit))
}

#[tauri::command]
pub async fn get_session(state: State<'_, AppState>, id: String) -> AppResult<Value> {
    let row: Option<SessionRow> = sqlx::query_as(
        "SELECT id, started_at, ended_at, status, source, name, category, classification, confidence, excluded \
         FROM sessions WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(state.db.pool())
    .await?;
    let session = require_row(row, &format!("session {id}"))?;
    let events: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, event_type, timestamp FROM events WHERE session_id = ? ORDER BY timestamp ASC LIMIT 5000",
    )
    .bind(&id)
    .fetch_all(state.db.pool())
    .await?;
    Ok(serde_json::json!({
        "session": session,
        "events": events.into_iter().map(|(id, event_type, timestamp)| serde_json::json!({
            "id": id, "event_type": event_type, "timestamp": timestamp,
        })).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
pub async fn merge_sessions(
    state: State<'_, AppState>,
    ids: Vec<String>,
    name: Option<String>,
) -> AppResult<String> {
    session::merge_sessions(&state.db, &ids, name.as_deref()).await
}

#[tauri::command]
pub async fn split_session(
    state: State<'_, AppState>,
    id: String,
    at_ms: i64,
) -> AppResult<String> {
    session::split_session(&state.db, &id, at_ms).await
}

#[tauri::command]
pub async fn update_session_classification(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    category: Option<String>,
    classification: String,
    excluded: bool,
) -> AppResult<()> {
    session::update_classification(
        &state.db,
        &id,
        name.as_deref(),
        category.as_deref(),
        &classification,
        excluded,
    )
    .await
}
