use crate::analysis::date_range;
use crate::error::AppResult;
use crate::models::Page;
use crate::repository::require_row;
use crate::util::{new_id, now_ms};
use crate::AppState;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ProcessModelRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub model_json: String,
    pub frequency_count: i64,
    pub avg_duration_ms: Option<i64>,
    pub confidence: f64,
    pub status: String,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ProcessStepRow {
    pub id: String,
    pub process_model_id: String,
    pub sequence_no: i64,
    pub action_type: String,
    pub application_name: Option<String>,
    pub description: String,
    pub event_type: Option<String>,
    pub confidence: f64,
    pub observed: bool,
}

#[tauri::command]
pub async fn list_process_models(
    state: State<'_, AppState>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Page<Value>> {
    let offset = offset.unwrap_or(0).max(0);
    let limit = limit.unwrap_or(100).clamp(1, 1000);
    let rows: Vec<ProcessModelRow> = sqlx::query_as(
        "SELECT * FROM process_models ORDER BY frequency_count DESC, created_at DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(state.db.pool())
    .await?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM process_models")
        .fetch_one(state.db.pool())
        .await?;
    let items = rows.into_iter().map(model_to_value).collect::<Result<Vec<_>, _>>()?;
    Ok(Page::new(items, total.0, offset, limit))
}

#[tauri::command]
pub async fn get_process_model(state: State<'_, AppState>, id: String) -> AppResult<Value> {
    let row: Option<ProcessModelRow> = sqlx::query_as("SELECT * FROM process_models WHERE id = ?")
        .bind(&id)
        .fetch_optional(state.db.pool())
        .await?;
    let row = require_row(row, &format!("process model {id}"))?;
    let steps: Vec<ProcessStepRow> = sqlx::query_as(
        "SELECT id, process_model_id, sequence_no, action_type, application_name, description, \
         event_type, confidence, observed FROM process_steps WHERE process_model_id = ? ORDER BY sequence_no",
    )
    .bind(&id)
    .fetch_all(state.db.pool())
    .await?;
    let variants: Vec<(String, i64)> = sqlx::query_as(
        "SELECT signature, frequency_count FROM process_variants WHERE process_model_id = ? ORDER BY frequency_count DESC",
    )
    .bind(&id)
    .fetch_all(state.db.pool())
    .await?;
    let mut value = model_to_value(row)?;
    let steps = steps
        .into_iter()
        .map(|s| serde_json::to_value(s))
        .collect::<Result<Vec<_>, _>>()?;
    let obj = value.as_object_mut().unwrap();
    obj.insert("steps".to_string(), serde_json::Value::Array(steps));
    obj.insert(
        "variants".to_string(),
        serde_json::to_value(variants.into_iter().map(|(signature, count)| {
            serde_json::json!({"signature": signature, "frequency_count": count})
        }).collect::<Vec<_>>())?,
    );
    Ok(value)
}

#[tauri::command]
pub async fn update_process_model(
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
    description: Option<String>,
    status: Option<String>,
) -> AppResult<()> {
    let row: Option<(String, String)> =
        sqlx::query_as("SELECT name, description FROM process_models WHERE id = ?")
            .bind(&id)
            .fetch_optional(state.db.pool())
            .await?;
    let (current_name, current_description) = require_row(row, &format!("process model {id}"))?;
    sqlx::query("UPDATE process_models SET name=?, description=?, status=COALESCE(?, status), updated_at=? WHERE id=?")
        .bind(name.unwrap_or(current_name))
        .bind(description.unwrap_or(current_description))
        .bind(status)
        .bind(now_ms())
        .bind(&id)
        .execute(state.db.pool())
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn archive_process_model(state: State<'_, AppState>, id: String) -> AppResult<()> {
    sqlx::query("UPDATE process_models SET status='archived', updated_at=? WHERE id=?")
        .bind(now_ms())
        .bind(&id)
        .execute(state.db.pool())
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn analyze_processes(
    state: State<'_, AppState>,
    date_from: Option<String>,
    date_to: Option<String>,
) -> AppResult<usize> {
    let settings = state.settings.read().await.clone();
    let params = date_range(&settings, date_from, date_to);
    let result = state
        .analysis
        .call_worker("analyze.processes", params.clone())
        .await?;
    let count = persist_models(&state, &result).await?;
    crate::repository::record_analysis_run(&state.db, &new_id("run"), "processes", &params).await?;
    Ok(count)
}

pub async fn persist_models(state: &AppState, result: &Value) -> AppResult<usize> {
    let models = result.get("process_models").and_then(Value::as_array)
        .or_else(|| result.as_array())
        .cloned()
        .unwrap_or_default();
    let mut count = 0usize;
    for model in models {
        let id = model["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() { continue; }
        let name = model["name"].as_str().unwrap_or("名称未設定").to_string();
        let description = model["description"].as_str().unwrap_or("").to_string();
        let frequency = model["frequency_count"].as_i64().unwrap_or(1);
        let average = model["average_duration_ms"].as_i64();
        let confidence = model["confidence"].as_f64().unwrap_or(0.5);
        let now = now_ms();
        let mut tx = state.db.pool().begin().await?;
        sqlx::query(
            "INSERT INTO process_models(id, name, description, model_json, frequency_count, avg_duration_ms, \
             confidence, status, source, created_at, updated_at) VALUES(?, ?, ?, ?, ?, ?, ?, 'discovered', 'observed', ?, ?) \
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description, \
             model_json=excluded.model_json, frequency_count=excluded.frequency_count, \
             avg_duration_ms=excluded.avg_duration_ms, confidence=excluded.confidence, updated_at=excluded.updated_at",
        )
        .bind(&id)
        .bind(&name)
        .bind(&description)
        .bind(serde_json::to_string(&model)?)
        .bind(frequency)
        .bind(average)
        .bind(confidence)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;

        if let Some(steps) = model["steps"].as_array() {
            for (index, step) in steps.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO process_steps(id, process_model_id, sequence_no, action_type, \
                     application_name, description, event_type, confidence, observed) \
                     VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?) \
                     ON CONFLICT(id) DO UPDATE SET description=excluded.description, confidence=excluded.confidence",
                )
                .bind(format!("step_{}_{}", id, index))
                .bind(&id)
                .bind(index as i64 + 1)
                .bind(step["action"].as_str().unwrap_or("unknown"))
                .bind(step["application"].as_str())
                .bind(step["description"].as_str().unwrap_or(""))
                .bind(step["event_type"].as_str())
                .bind(step["confidence"].as_f64().unwrap_or(0.5))
                .bind(1)
                .execute(&mut *tx)
                .await?;
            }
        }
        if let Some(variants) = model["variants"].as_array() {
            for variant in variants {
                sqlx::query(
                    "INSERT INTO process_variants(id, process_model_id, signature, steps_json, frequency_count, avg_duration_ms) \
                     VALUES(?, ?, ?, ?, ?, ?) \
                     ON CONFLICT(id) DO UPDATE SET frequency_count=excluded.frequency_count",
                )
                .bind(format!("var_{}_{}", id, &variant["signature"].as_str().unwrap_or("default")))
                .bind(&id)
                .bind(variant["signature"].as_str().unwrap_or("default"))
                .bind(variant["steps"].to_string())
                .bind(variant["frequency_count"].as_i64().unwrap_or(1))
                .bind(variant["avg_duration_ms"].as_i64())
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        count += 1;
    }
    Ok(count)
}

pub fn model_to_value(row: ProcessModelRow) -> AppResult<Value> {
    let model: Value = serde_json::from_str(&row.model_json).unwrap_or(serde_json::Value::Null);
    let mut value = serde_json::to_value(row)?;
    value.as_object_mut().unwrap().insert("model".to_string(), model);
    Ok(value)
}

