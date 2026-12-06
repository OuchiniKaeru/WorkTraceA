use crate::analysis::date_range;
use crate::error::{AppResult, AppError};
use crate::models::Page;
use crate::repository::require_row;
use crate::util::{new_id, now_ms};
use crate::workflow::{export_triga_yaml as build_triga_yaml, validate_ir, ValidationReport, WorkflowIr};
use crate::AppState;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct CandidateRow {
    pub id: String,
    pub process_model_id: String,
    pub score: f64,
    pub rank: String,
    pub score_details_json: String,
    pub recommendation_json: String,
    pub estimated_saving_ms: Option<i64>,
    pub implementation_effort: String,
    pub status: String,
    pub created_at: i64,
}

#[tauri::command]
pub async fn list_automation_candidates(
    state: State<'_, AppState>,
    offset: Option<i64>,
    limit: Option<i64>,
) -> AppResult<Page<CandidateRow>> {
    let offset = offset.unwrap_or(0).max(0);
    let limit = limit.unwrap_or(100).clamp(1, 1000);
    let rows: Vec<CandidateRow> = sqlx::query_as(
        "SELECT * FROM automation_candidates ORDER BY score DESC, created_at DESC LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(state.db.pool())
    .await?;
    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM automation_candidates")
        .fetch_one(state.db.pool())
        .await?;
    Ok(Page::new(rows, total.0, offset, limit))
}

#[tauri::command]
pub async fn get_automation_candidate(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Value> {
    let row: Option<CandidateRow> = sqlx::query_as("SELECT * FROM automation_candidates WHERE id = ?")
        .bind(&id)
        .fetch_optional(state.db.pool())
        .await?;
    Ok(serde_json::to_value(require_row(row, &format!("candidate {id}"))?)?)
}

#[tauri::command]
pub async fn analyze_automation_candidate(
    state: State<'_, AppState>,
    process_model_id: String,
    date_from: Option<String>,
    date_to: Option<String>,
) -> AppResult<String> {
    let model_row: Option<(String,)> =
        sqlx::query_as("SELECT model_json FROM process_models WHERE id = ?")
            .bind(&process_model_id)
            .fetch_optional(state.db.pool())
            .await?;
    let model_json: Value = serde_json::from_str(&require_row(model_row, "process model")?.0)?;
    let settings = state.settings.read().await.clone();
    let params = serde_json::json!({
        "process_model_id": process_model_id,
        "process_model": model_json,
        "range": date_range(&settings, date_from, date_to),
    });

    // Statistical scoring also works when the external AI agent is unavailable.
    let evaluation = match state
        .analysis
        .call_worker("analyze.automation", params.clone())
        .await
    {
        Ok(result) => result,
        Err(err) => {
            tracing::warn!("worker automation analysis unavailable, using local scorer: {err}");
            local_score(&model_json)
        }
    };

    let score = evaluation["score"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0);
    let details = evaluation
        .get("score_details")
        .cloned()
        .unwrap_or_else(|| evaluation.clone());
    let saving = evaluation["estimated_saving_ms"].as_i64().or_else(|| {
        let avg = model_json["average_duration_ms"].as_i64().unwrap_or(0);
        let frequency = model_json["frequency_count"].as_i64().unwrap_or(0);
        if avg > 0 && frequency > 0 { Some(avg * frequency * 12 / 10) } else { None }
    });
    let recommendation = evaluation.get("recommendation").cloned().unwrap_or_else(|| {
        serde_json::json!({
            "method": "workflow_automation",
            "human_review_required": true,
            "missing_information": ["対象フォルダ", "認証情報の扱い"],
        })
    });
    let effort = evaluation["implementation_effort"].as_str().unwrap_or("medium").to_string();
    let id = new_id("cand");
    sqlx::query(
        "INSERT INTO automation_candidates(id, process_model_id, score, rank, score_details_json, \
         recommendation_json, estimated_saving_ms, implementation_effort, status, created_at) \
         VALUES(?, ?, ?, ?, ?, ?, ?, ?, 'proposed', ?)",
    )
    .bind(&id)
    .bind(&process_model_id)
    .bind(score)
    .bind(rank(score))
    .bind(serde_json::to_string(&details)?)
    .bind(serde_json::to_string(&recommendation)?)
    .bind(saving)
    .bind(effort)
    .bind(now_ms())
    .execute(state.db.pool())
    .await?;
    Ok(id)
}

fn rank(score: f64) -> &'static str {
    if score >= 80.0 { "A" } else if score >= 65.0 { "B" } else if score >= 45.0 { "C" } else { "D" }
}

fn local_score(model: &Value) -> Value {
    let frequency = model["frequency_count"].as_f64().unwrap_or(1.0);
    let confidence = model["confidence"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0);
    let has_structured = model["steps"].as_array().map(|steps| {
        steps.iter().any(|s| matches!(s["action"].as_str(), Some("data.prepare" | "python.script")))
    }).unwrap_or(false);
    let frequency_score = (frequency * 10.0).min(100.0);
    let stability = confidence * 100.0;
    let structured = if has_structured { 75.0 } else { 45.0 };
    let integration = 60.0;
    let low_judgment = 55.0;
    let low_exception = stability;
    let impact = 65.0;
    let score = frequency_score * 0.20
        + stability * 0.20
        + structured * 0.15
        + integration * 0.15
        + low_judgment * 0.10
        + low_exception * 0.10
        + impact * 0.10;
    serde_json::json!({
        "score": score,
        "score_details": {
            "frequency": frequency_score,
            "stability": stability,
            "structured_data": structured,
            "integration": integration,
            "low_judgment": low_judgment,
            "low_exception": low_exception,
            "impact": impact,
        },
        "implementation_effort": "medium",
        "recommendation": {
            "method": "workflow_automation",
            "human_review_required": true,
            "missing_information": ["対象フォルダ", "入力データ形式"],
        },
    })
}

#[tauri::command]
pub async fn update_candidate_status(
    state: State<'_, AppState>,
    id: String,
    status: String,
) -> AppResult<()> {
    if !["proposed", "accepted", "rejected", "implemented"].contains(&status.as_str()) {
        return Err(AppError::Validation("invalid candidate status".into()));
    }
    sqlx::query("UPDATE automation_candidates SET status=? WHERE id=?")
        .bind(status)
        .bind(id)
        .execute(state.db.pool())
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn generate_workflow_ir(
    state: State<'_, AppState>,
    process_model_id: String,
) -> AppResult<Value> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT model_json FROM process_models WHERE id = ?")
            .bind(&process_model_id)
            .fetch_optional(state.db.pool())
            .await?;
    let model: Value = serde_json::from_str(&require_row(row, "process model")?.0)?;
    let ir = WorkflowIr::from_process_model(&process_model_id, &model);
    let report = validate_ir(&ir);
    let now = now_ms();
    sqlx::query(
        "INSERT INTO workflow_drafts(id, process_model_id, ir_json, target_system, validation_json, status, created_at, updated_at) \
         VALUES(?, ?, ?, 'trigA', ?, 'draft', ?, ?)",
    )
    .bind(&ir.workflow.id)
    .bind(&process_model_id)
    .bind(serde_json::to_string(&ir)?)
    .bind(serde_json::to_string(&report)?)
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await?;
    Ok(serde_json::to_value(ir)?)
}

#[tauri::command]
pub async fn validate_workflow_ir(ir: Value) -> AppResult<ValidationReport> {
    let ir: WorkflowIr = serde_json::from_value(ir)?;
    Ok(validate_ir(&ir))
}

#[tauri::command]
pub async fn export_triga_yaml(
    state: State<'_, AppState>,
    ir: Value,
    draft_id: Option<String>,
) -> AppResult<Value> {
    let ir: WorkflowIr = serde_json::from_value(ir)?;
    let (yaml, report) = build_triga_yaml(&ir)?;
    let id = draft_id.unwrap_or_else(|| ir.workflow.id.clone());
    let result = serde_json::json!({
        "draft_id": id,
        "yaml": yaml,
        "validation": report,
    });
    sqlx::query(
        "UPDATE workflow_drafts SET yaml_text=?, validation_json=?, status=CASE WHEN ?='true' THEN 'validated' ELSE status END, updated_at=? WHERE id=?",
    )
    .bind(&yaml)
    .bind(serde_json::to_string(&report)?)
    .bind((report.valid).to_string())
    .bind(now_ms())
    .bind(&id)
    .execute(state.db.pool())
    .await?;
    Ok(result)
}

#[tauri::command]
pub async fn list_workflow_drafts(
    state: State<'_, AppState>,
) -> AppResult<Vec<Value>> {
    let rows: Vec<(String, String, String, Option<String>, String, String)> = sqlx::query_as(
        "SELECT id, process_model_id, ir_json, yaml_text, validation_json, status FROM workflow_drafts ORDER BY updated_at DESC LIMIT 100",
    )
    .fetch_all(state.db.pool())
    .await?;
    rows.into_iter()
        .map(|(id, process_model_id, ir, yaml, validation, status)| {
            Ok(serde_json::json!({
                "id": id,
                "process_model_id": process_model_id,
                "ir": serde_json::from_str::<Value>(&ir)?,
                "yaml": yaml,
                "validation": serde_json::from_str::<Value>(&validation)?,
                "status": status,
            }))
        })
        .collect()
}
