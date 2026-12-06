use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::repository::require_row;
use crate::util::{new_id, now_ms};

pub async fn start_session(db: &Database, source: &str) -> AppResult<String> {
    let id = new_id("session");
    let now = now_ms();
    sqlx::query(
        "INSERT INTO sessions(id, started_at, status, source, classification, confidence, created_at) \
         VALUES(?, ?, 'recording', ?, 'unclassified', 0.0, ?)",
    )
    .bind(&id)
    .bind(now)
    .bind(source)
    .bind(now)
    .execute(db.pool())
    .await?;
    Ok(id)
}

pub async fn set_status(db: &Database, id: &str, status: &str) -> AppResult<()> {
    sqlx::query("UPDATE sessions SET status = ? WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(db.pool())
        .await?;
    Ok(())
}

pub async fn end_session(db: &Database, id: &str) -> AppResult<()> {
    let started: Option<(i64,)> = sqlx::query_as("SELECT started_at FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(db.pool())
        .await?;
    if let Some((started_at,)) = started {
        sqlx::query("UPDATE sessions SET status='completed', ended_at=? WHERE id=?")
            .bind(now_ms().max(started_at))
            .bind(id)
            .execute(db.pool())
            .await?;
    }
    Ok(())
}

pub async fn update_classification(
    db: &Database,
    id: &str,
    name: Option<&str>,
    category: Option<&str>,
    classification: &str,
    excluded: bool,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE sessions SET name=?, category=?, classification=?, excluded=? WHERE id=?",
    )
    .bind(name)
    .bind(category)
    .bind(classification)
    .bind(excluded as i64)
    .bind(id)
    .execute(db.pool())
    .await?;
    sqlx::query("INSERT INTO session_corrections(id, session_id, correction, created_at) VALUES(?, ?, ?, ?)")
        .bind(new_id("corr"))
        .bind(id)
        .bind(serde_json::json!({"name": name, "category": category, "classification": classification, "excluded": excluded}).to_string())
        .bind(now_ms())
        .execute(db.pool())
        .await?;
    Ok(())
}

pub async fn merge_sessions(db: &Database, ids: &[String], name: Option<&str>) -> AppResult<String> {
    if ids.len() < 2 {
        return Err(AppError::Validation("at least two sessions are required".into()));
    }
    let mut tx = db.pool().begin().await?;
    let mut started = i64::MAX;
    let mut ended = 0i64;
    for id in ids {
        let row: Option<(i64, Option<i64>)> =
            sqlx::query_as("SELECT started_at, ended_at FROM sessions WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        let (s, e) = require_row(row, &format!("session {id}"))?;
        started = started.min(s);
        ended = ended.max(e.unwrap_or_else(now_ms));
    }
    let merged_id = new_id("session");
    sqlx::query(
        "INSERT INTO sessions(id, started_at, ended_at, status, source, name, classification, confidence, created_at) \
         VALUES(?, ?, ?, 'completed', 'desktop', ?, 'reviewed', 1.0, ?)",
    )
    .bind(&merged_id)
    .bind(started)
    .bind(ended)
    .bind(name)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?;
    for id in ids {
        sqlx::query("UPDATE events SET session_id = ? WHERE session_id = ?")
            .bind(&merged_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sessions WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(merged_id)
}

pub async fn split_session(db: &Database, id: &str, at_ms: i64) -> AppResult<String> {
    let row: Option<(i64, String)> = sqlx::query_as("SELECT started_at, source FROM sessions WHERE id = ?")
        .bind(id)
        .fetch_optional(db.pool())
        .await?;
    let (started_at, source) = require_row(row, &format!("session {id}"))?;
    if at_ms <= started_at {
        return Err(AppError::Validation("split time must be after session start".into()));
    }
    let new_id = new_id("session");
    let mut tx = db.pool().begin().await?;
    sqlx::query(
        "INSERT INTO sessions(id, started_at, ended_at, status, source, classification, confidence, created_at) \
         VALUES(?, ?, ?, 'completed', ?, 'unclassified', 0.5, ?)",
    )
    .bind(&new_id)
    .bind(at_ms)
    .bind(now_ms())
    .bind(source)
    .bind(now_ms())
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE sessions SET ended_at=? WHERE id=?")
        .bind(at_ms)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE events SET session_id = ? WHERE session_id = ? AND timestamp >= ?")
        .bind(&new_id)
        .bind(id)
        .bind(at_ms)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(new_id)
}
