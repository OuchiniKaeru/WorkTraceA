use crate::analysis::date_range;
use crate::error::{AppResult, AppError};
use crate::models::{DashboardSummary, Page};
use crate::AppState;
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub async fn start_analysis(
    state: State<'_, AppState>,
    analysis_type: String,
    date_from: Option<String>,
    date_to: Option<String>,
) -> AppResult<String> {
    let settings = state.settings.read().await.clone();
    let params = date_range(&settings, date_from, date_to);
    state.analysis.start_analysis(&analysis_type, params).await
}

#[tauri::command]
pub async fn get_analysis_status(state: State<'_, AppState>, id: String) -> AppResult<Value> {
    let row: Option<(String, i64, Option<i64>, String, Option<String>, Option<String>, i64)> =
        sqlx::query_as(
            "SELECT analysis_type, started_at, finished_at, status, result_json, error_message, cancel_requested \
             FROM analysis_runs WHERE id = ?",
        )
        .bind(&id)
        .fetch_optional(state.db.pool())
        .await?;
    let (analysis_type, started_at, finished_at, status, result, error, cancelled) =
        row.ok_or_else(|| AppError::NotFound(format!("analysis run {id}")))?;
    Ok(serde_json::json!({
        "id": id,
        "analysis_type": analysis_type,
        "started_at": started_at,
        "finished_at": finished_at,
        "status": status,
        "result": result.and_then(|v| serde_json::from_str::<Value>(&v).ok()),
        "error_message": error,
        "cancel_requested": cancelled != 0,
    }))
}

#[tauri::command]
pub async fn cancel_analysis(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.analysis.request_cancel(&id).await
}

#[tauri::command]
pub async fn list_analysis_runs(
    state: State<'_, AppState>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Page<Value>> {
    let offset = offset.unwrap_or(0).max(0);
    let limit = limit.unwrap_or(50).clamp(1, 500);
    let rows: Vec<(String, String, i64, Option<i64>, String, Option<String>)> = sqlx::query_as(
        "SELECT id, analysis_type, started_at, finished_at, status, error_message \
         FROM analysis_runs ORDER BY started_at DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(state.db.pool())
    .await?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM analysis_runs")
        .fetch_one(state.db.pool())
        .await?;
    let items = rows
        .into_iter()
        .map(|(id, analysis_type, started_at, finished_at, status, error)| {
            serde_json::json!({
                "id": id,
                "analysis_type": analysis_type,
                "started_at": started_at,
                "finished_at": finished_at,
                "status": status,
                "error_message": error,
            })
        })
        .collect();
    Ok(Page::new(items, total.0, offset, limit))
}

#[tauri::command]
pub async fn preview_ai_input(
    state: State<'_, AppState>,
    process_model_id: String,
) -> AppResult<Value> {
    let row: Option<(String,)> = sqlx::query_as("SELECT model_json FROM process_models WHERE id = ?")
        .bind(&process_model_id)
        .fetch_optional(state.db.pool())
        .await?;
    let model: Value = serde_json::from_str(&require(row, "process model")?.0)?;
    let steps = model["steps"].as_array().cloned().unwrap_or_default();
    let context = serde_json::json!({
        "process_model_id": process_model_id,
        "name": model["name"],
        "description": model["description"],
        "frequency_count": model["frequency_count"],
        "average_duration_ms": model["average_duration_ms"],
        "confidence": model["confidence"],
        "events_summary": steps.iter().map(|s| serde_json::json!({
            "action": s["action"],
            "application": s["application"],
            "description": s["description"],
            "observed": true,
        })).collect::<Vec<_>>(),
        "variants": model["variants"],
    });
    let settings = state.settings.read().await.clone();
    let adapter = crate::analysis::AiAgentAdapter::new(
        state.db.clone(),
        crate::privacy::PrivacyFilter::new(&settings),
    );
    Ok(adapter.build_request("process_understanding", context, "process-understanding.schema.json"))
}

#[tauri::command]
pub async fn run_ai_task(
    state: State<'_, AppState>,
    provider_id: String,
    task_id: String,
    process_model_id: String,
    input: Option<Value>,
) -> AppResult<Value> {
    let settings = state.settings.read().await.clone();
    if !settings.privacy.external_ai_enabled || !settings.ai.enabled {
        return Err(AppError::Agent(
            "external AI agent is disabled by privacy settings".into(),
        ));
    }
    let context = match input {
        Some(value) => value,
        None => {
            let row: Option<(String,)> =
                sqlx::query_as("SELECT model_json FROM process_models WHERE id = ?")
                    .bind(&process_model_id)
                    .fetch_optional(state.db.pool())
                    .await?;
            serde_json::from_str(&require(row, "process model")?.0)?
        }
    };
    let run_id = crate::util::new_id("run");
    crate::repository::record_analysis_run(&state.db, &run_id, &format!("ai:{task_id}"), &serde_json::json!({})).await?;
    let adapter = crate::analysis::AiAgentAdapter::new(
        state.db.clone(),
        crate::privacy::PrivacyFilter::new(&settings),
    );
    let result = adapter
        .run_task(
            &provider_id,
            &task_id,
            Some(&process_model_id),
            context,
            Some(&run_id),
        )
        .await?;
    crate::repository::finish_analysis_run(
        &state.db,
        &run_id,
        "completed",
        Some(&result),
        None,
    )
    .await?;
    Ok(result)
}

#[tauri::command]
pub async fn get_dashboard_summary(state: State<'_, AppState>) -> AppResult<DashboardSummary> {
    let status = state.recorder.status().await;
    let capabilities = state.recorder.capabilities().await;
    let today_start = {
        let now = chrono::Local::now();
        now.date_naive()
            .and_hms_opt(0, 0, 0)
            .and_then(|dt| dt.and_local_timezone(chrono::Local).single())
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(0)
    };
    let events_today: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM events WHERE timestamp >= ?")
        .bind(today_start)
        .fetch_one(state.db.pool())
        .await?;
    let sessions_today: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sessions WHERE started_at >= ?")
        .bind(today_start)
        .fetch_one(state.db.pool())
        .await?;
    let recording_ms: (Option<i64>,) = sqlx::query_as(
        "SELECT SUM(ended_at - started_at) FROM sessions WHERE started_at >= ? AND ended_at IS NOT NULL",
    )
    .bind(today_start)
    .fetch_one(state.db.pool())
    .await?;
    let process_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM process_models WHERE status != 'archived'")
        .fetch_one(state.db.pool())
        .await?;
    let candidate_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM automation_candidates")
        .fetch_one(state.db.pool())
        .await?;
    let saving: (Option<i64>,) =
        sqlx::query_as("SELECT SUM(estimated_saving_ms) FROM automation_candidates WHERE status != 'rejected'")
            .fetch_one(state.db.pool())
            .await?;

    let recent_process_rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, name, frequency_count FROM process_models ORDER BY updated_at DESC LIMIT 5",
    )
    .fetch_all(state.db.pool())
    .await?;
    let recent_analysis_rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT id, analysis_type, started_at FROM analysis_runs ORDER BY started_at DESC LIMIT 5",
    )
    .fetch_all(state.db.pool())
    .await?;
    Ok(DashboardSummary {
        recording_status: status.status,
        events_today: events_today.0,
        recording_minutes_today: recording_ms.0.unwrap_or(0) / 60_000,
        sessions_today: sessions_today.0,
        process_count: process_count.0,
        automation_candidate_count: candidate_count.0,
        estimated_saving_hours: saving.0.unwrap_or(0) as f64 / 3_600_000.0,
        recent_processes: recent_process_rows
            .into_iter()
            .map(|(id, name, frequency_count)| serde_json::json!({"id": id, "name": name, "frequency_count": frequency_count}))
            .collect(),
        recent_analyses: recent_analysis_rows
            .into_iter()
            .map(|(id, analysis_type, started_at)| serde_json::json!({"id": id, "analysis_type": analysis_type, "started_at": started_at}))
            .collect(),
        capabilities,
        dropped_events: status.dropped_events as i64,
    })
}

fn require<T>(value: Option<T>, what: &str) -> AppResult<T> {
    value.ok_or_else(|| AppError::NotFound(what.to_string()))
}
