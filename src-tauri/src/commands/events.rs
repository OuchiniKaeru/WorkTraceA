use crate::error::{AppError, AppResult};
use crate::config::AppSettings;
use crate::exporter::export_events as write_export;
use crate::models::{Actor, ActorType, EventQuery, EventStatistics, Page, WorkEvent};
use crate::privacy::PrivacyFilter;
use crate::repository::{insert_event_batch, require_row, EventRow, EVENT_COLUMNS};
use crate::AppState;
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub async fn list_events(
    state: State<'_, AppState>,
    query: EventQuery,
) -> AppResult<Page<Value>> {
    let offset = query.offset.unwrap_or(0).max(0);
    let limit = query.limit.unwrap_or(100).clamp(1, 1000);
    let sql = format!(
        "SELECT {EVENT_COLUMNS} FROM events WHERE 1=1 \
         AND (?1 IS NULL OR timestamp >= ?1) \
         AND (?2 IS NULL OR timestamp <= ?2) \
         AND (?3 IS NULL OR event_type = ?3) \
         AND (?4 IS NULL OR application_id IN (SELECT id FROM applications WHERE display_name = ?4 OR process_name = ?4)) \
         AND (?5 IS NULL OR session_id = ?5) \
         ORDER BY timestamp DESC LIMIT ?6 OFFSET ?7"
    );
    let from = date_ms(query.date_from.as_deref(), true)?;
    let to = date_ms(query.date_to.as_deref(), false)?;
    let rows: Vec<EventRow> = sqlx::query_as(&sql)
        .bind(from)
        .bind(to)
        .bind(query.event_type.as_deref())
        .bind(query.application.as_deref())
        .bind(query.session_id.as_deref())
        .bind(limit)
        .bind(offset)
        .fetch_all(state.db.pool())
        .await?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM events")
        .fetch_one(state.db.pool())
        .await?;
    let items = rows
        .into_iter()
        .map(|row| serde_json::to_value(row.into_event()?).map_err(AppError::from))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Page::new(items, total.0, offset, limit))
}

#[tauri::command]
pub async fn get_event(state: State<'_, AppState>, id: String) -> AppResult<Value> {
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events WHERE id = ?");
    let row: Option<EventRow> = sqlx::query_as(&sql).bind(&id).fetch_optional(state.db.pool()).await?;
    let row = require_row(row, &format!("event {id}"))?;
    Ok(serde_json::to_value(row.into_event()?)?)
}

#[tauri::command]
pub async fn get_event_statistics(
    state: State<'_, AppState>,
    query: EventQuery,
) -> AppResult<EventStatistics> {
    let from = date_ms(query.date_from.as_deref(), true)?;
    let to = date_ms(query.date_to.as_deref(), false)?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM events").fetch_one(state.db.pool()).await?;
    let by_type_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT event_type, COUNT(*) FROM events GROUP BY event_type ORDER BY COUNT(*) DESC",
    )
    .fetch_all(state.db.pool())
    .await?;
    let by_app_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT COALESCE(a.display_name, 'unknown'), COUNT(*) FROM events e \
         LEFT JOIN applications a ON a.id = e.application_id \
         GROUP BY a.display_name ORDER BY COUNT(*) DESC LIMIT 20",
    )
    .fetch_all(state.db.pool())
    .await?;
    let today_start = today_start_ms();
    let events_today: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM events WHERE timestamp >= ?")
            .bind(today_start)
            .fetch_one(state.db.pool())
            .await?;
    let recording_ms: (Option<i64>,) = sqlx::query_as(
        "SELECT SUM(ended_at - started_at) FROM sessions WHERE started_at >= ? AND ended_at IS NOT NULL",
    )
    .bind(today_start)
    .fetch_one(state.db.pool())
    .await?;
    let _ = (from, to); // range is reserved for future filtered aggregates
    Ok(EventStatistics {
        total_events: total.0,
        events_today: events_today.0,
        by_type: by_type_rows.into_iter().collect(),
        by_application: by_app_rows.into_iter().collect(),
        recording_ms_today: recording_ms.0.unwrap_or(0),
    })
}

#[tauri::command]
pub async fn delete_events(
    state: State<'_, AppState>,
    ids: Vec<String>,
    before: Option<String>,
) -> AppResult<u64> {
    let mut tx = state.db.pool().begin().await?;
    let mut deleted = 0u64;
    if !ids.is_empty() {
        for chunk in ids.chunks(500) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!("DELETE FROM events WHERE id IN ({placeholders})");
            let mut query = sqlx::query(&sql);
            for id in chunk { query = query.bind(id); }
            deleted += query.execute(&mut *tx).await?.rows_affected();
        }
    }
    if let Some(before) = before {
        if let Some(ms) = date_ms(Some(&before), true)? {
            deleted += sqlx::query("DELETE FROM events WHERE timestamp < ?")
                .bind(ms)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        }
    }
    tx.commit().await?;
    Ok(deleted)
}

#[tauri::command]
pub async fn export_events(
    state: State<'_, AppState>,
    format: String,
    query: EventQuery,
    output_path: String,
) -> AppResult<usize> {
    write_export(&state.db, &format, &query, &output_path).await
}

/// Imports AI agent observation events from JSONL (spec section 13.4).
/// Content fields (prompts, tool arguments/results) are never imported.
#[tauri::command]
pub async fn import_agent_events(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<usize> {
    let content = tokio::fs::read_to_string(&path).await?;
    let settings: AppSettings = state.settings.read().await.clone();
    let filter = PrivacyFilter::new(&settings);
    let session_id = crate::session::start_session(&state.db, "agent").await?;
    let mut accepted = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        let raw: serde_json::Value = serde_json::from_str(line)?;
        let event_type = raw["event_type"].as_str().unwrap_or("");
        if !event_type.starts_with("agent.") { continue; }
        let timestamp = raw["timestamp"].as_i64().unwrap_or_else(crate::util::now_ms);
        let mut event = WorkEvent::new(
            raw["event_id"].as_str().map(str::to_string).unwrap_or_else(|| crate::util::new_id("evt")),
            session_id.clone(),
            raw["source"].as_str().unwrap_or("agent"),
            event_type,
            timestamp,
        );
        event.actor = Actor {
            actor_type: ActorType::Agent,
            id: raw["actor"]["id"].as_str().map(str::to_string),
        };
        if let Some(attrs) = raw["attributes"].as_object() {
            // Keep only bounded metadata; prompts/arguments/results are dropped.
            let mut safe = serde_json::Map::new();
            for key in ["task_id", "tool_name", "success", "duration_ms", "error_type", "approvals"] {
                if let Some(value) = attrs.get(key) {
                    if value.is_string() || value.is_number() || value.is_boolean() {
                        safe.insert(key.to_string(), value.clone());
                    }
                }
            }
            event.attributes = serde_json::Value::Object(safe);
        }
        if !filter.apply(&mut event) { continue; }
        if event_type.starts_with("agent.tool") {
            let _ = sqlx::query(
                "INSERT INTO agent_traces(id, session_id, actor_id, task_id, tool_name, started_at, ended_at, success, attributes_json) \
                 VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&event.event_id)
            .bind(&session_id)
            .bind(event.actor.id.as_deref().unwrap_or(""))
            .bind(event.attributes["task_id"].as_str())
            .bind(event.attributes["tool_name"].as_str())
            .bind(timestamp)
            .bind(timestamp)
            .bind(event.attributes["success"].as_bool().map(|v| v as i64))
            .bind(serde_json::to_string(&event.attributes)?)
            .execute(state.db.pool())
            .await;
        }
        accepted.push(event);
    }
    let count = accepted.len();
    insert_event_batch(&state.db, &accepted).await?;
    crate::session::end_session(&state.db, &session_id).await?;
    Ok(count)
}

fn today_start_ms() -> i64 {
    chrono::Local::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|dt| dt.and_local_timezone(chrono::Local).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(0)
}

fn date_ms(value: Option<&str>, start: bool) -> AppResult<Option<i64>> {
    match value {
        None => Ok(None),
        Some(date) => {
            let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
                .map_err(|_| AppError::Validation(format!("invalid date: {date}")))?;
            let time = if start { date.and_hms_opt(0, 0, 0) } else { date.and_hms_opt(23, 59, 59) };
            Ok(time
                .and_then(|t| t.and_local_timezone(chrono::Local).single())
                .map(|dt| dt.timestamp_millis()))
        }
    }
}
