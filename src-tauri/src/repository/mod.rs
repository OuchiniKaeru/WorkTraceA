use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{Actor, ActorType, ApplicationInfo, PrivacyInfo, TargetInfo, WorkEvent};
use crate::util::{hash_string, now_ms, to_iso_utc};

#[derive(Debug, sqlx::FromRow)]
pub struct EventRow {
    pub id: String,
    pub session_id: String,
    pub timestamp: i64,
    pub event_type: String,
    pub source: String,
    pub actor_type: String,
    pub actor_id: Option<String>,
    pub application_json: Option<String>,
    pub target_type: Option<String>,
    pub target_ref: Option<String>,
    pub target_json: Option<String>,
    pub attributes_json: String,
    pub privacy_json: String,
    pub schema_version: String,
}

impl EventRow {
    pub fn into_event(self) -> AppResult<WorkEvent> {
        let application: Option<ApplicationInfo> = match self.application_json {
            Some(json) => Some(serde_json::from_str(&json)?),
            None => None,
        };
        let target: Option<TargetInfo> = match self.target_json {
            Some(json) => Some(serde_json::from_str(&json)?),
            None => self.target_ref.map(|path| TargetInfo {
                target_type: self.target_type.unwrap_or_else(|| "unknown".to_string()),
                path: Some(path),
                extension: None,
                title: None,
                url: None,
            }),
        };
        let privacy: PrivacyInfo = serde_json::from_str(&self.privacy_json)
            .unwrap_or_default();
        Ok(WorkEvent {
            event_id: self.id,
            schema_version: self.schema_version,
            timestamp: self.timestamp,
            timestamp_iso: to_iso_utc(self.timestamp),
            session_id: self.session_id,
            source: self.source,
            event_type: self.event_type,
            actor: Actor {
                actor_type: ActorType::parse(&self.actor_type),
                id: self.actor_id,
            },
            application,
            target,
            attributes: serde_json::from_str(&self.attributes_json)
                .unwrap_or_else(|_| serde_json::json!({})),
            privacy,
        })
    }
}

pub fn application_id(app: &ApplicationInfo) -> String {
    let key = format!("{}|{}", app.process_name, app.executable_path.as_deref().unwrap_or(""));
    format!("app_{}", &hash_string(&key)[..16])
}

pub fn file_id(path: &str) -> String {
    format!("file_{}", &hash_string(path)[..16])
}

pub async fn ensure_session(db: &Database, id: &str, started_at: i64, source: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO sessions(id, started_at, status, source, classification, confidence, created_at) \
         VALUES(?, ?, 'recording', ?, 'unclassified', 0.0, ?)",
    )
    .bind(id)
    .bind(started_at)
    .bind(source)
    .bind(now_ms())
    .execute(db.pool())
    .await?;
    Ok(())
}

pub async fn upsert_application(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    app: &ApplicationInfo,
    timestamp: i64,
) -> AppResult<String> {
    let id = application_id(app);
    sqlx::query(
        "INSERT INTO applications(id, process_name, display_name, executable_path, first_seen_at, last_seen_at) \
         VALUES(?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET display_name=excluded.display_name, last_seen_at=excluded.last_seen_at",
    )
    .bind(&id)
    .bind(&app.process_name)
    .bind(&app.name)
    .bind(&app.executable_path)
    .bind(timestamp)
    .bind(timestamp)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn upsert_file(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    target: &TargetInfo,
    timestamp: i64,
) -> AppResult<String> {
    let path = target.path.clone().unwrap_or_default();
    let id = file_id(&path);
    sqlx::query(
        "INSERT INTO files(id, normalized_path, extension, first_seen_at, last_seen_at) \
         VALUES(?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET last_seen_at=excluded.last_seen_at",
    )
    .bind(&id)
    .bind(&path)
    .bind(&target.extension)
    .bind(timestamp)
    .bind(timestamp)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn insert_event_batch(db: &Database, events: &[WorkEvent]) -> AppResult<usize> {
    if events.is_empty() {
        return Ok(0);
    }
    let mut tx = db.pool().begin().await?;
    for event in events {
        let app_id = match &event.application {
            Some(app) => Some(upsert_application(&mut tx, app, event.timestamp).await?),
            None => None,
        };
        let target_json = match &event.target {
            Some(target) => Some(serde_json::to_string(target)?),
            None => None,
        };
        let target_ref = event
            .target
            .as_ref()
            .and_then(|t| t.path.clone().or_else(|| t.title.clone()).or_else(|| t.url.clone()));
        let target_type = event.target.as_ref().map(|t| t.target_type.clone());
        let application_json = match &event.application {
            Some(app) => Some(serde_json::to_string(app)?),
            None => None,
        };
        if let Some(target) = &event.target {
            if target.path.is_some() {
                let _ = upsert_file(&mut tx, target, event.timestamp).await?;
            }
        }
        sqlx::query(
            "INSERT OR REPLACE INTO events(\
                id, session_id, timestamp, event_type, source, actor_type, actor_id, \
                application_id, application_json, target_type, target_ref, target_json, \
                attributes_json, privacy_json, schema_version) \
             VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&event.event_id)
        .bind(&event.session_id)
        .bind(event.timestamp)
        .bind(&event.event_type)
        .bind(&event.source)
        .bind(event.actor.actor_type.as_str())
        .bind(&event.actor.id)
        .bind(app_id)
        .bind(application_json)
        .bind(target_type)
        .bind(target_ref)
        .bind(target_json)
        .bind(serde_json::to_string(&event.attributes)?)
        .bind(serde_json::to_string(&event.privacy)?)
        .bind(&event.schema_version)
        .execute(&mut *tx)
        .await?;
    }
    let count = events.len();
    tx.commit().await?;
    Ok(count)
}

pub const EVENT_COLUMNS: &str =
    "id, session_id, timestamp, event_type, source, actor_type, actor_id, application_json, \
     target_type, target_ref, target_json, attributes_json, privacy_json, schema_version";

pub async fn record_event_loss(db: &Database, reason: &str, count: u64) -> AppResult<()> {
    if count == 0 {
        return Ok(());
    }
    sqlx::query("INSERT INTO event_loss(observed_at, reason, lost_count) VALUES(?, ?, ?)")
        .bind(now_ms())
        .bind(reason)
        .bind(count as i64)
        .execute(db.pool())
        .await?;
    Ok(())
}

pub async fn record_analysis_run(
    db: &Database,
    id: &str,
    analysis_type: &str,
    input_range: &serde_json::Value,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO analysis_runs(id, analysis_type, started_at, status, input_range_json) \
         VALUES(?, ?, ?, 'running', ?)",
    )
    .bind(id)
    .bind(analysis_type)
    .bind(now_ms())
    .bind(serde_json::to_string(input_range)?)
    .execute(db.pool())
    .await?;
    Ok(())
}

pub async fn finish_analysis_run(
    db: &Database,
    id: &str,
    status: &str,
    result: Option<&serde_json::Value>,
    error: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE analysis_runs SET finished_at=?, status=?, result_json=?, error_message=? WHERE id=?",
    )
    .bind(now_ms())
    .bind(status)
    .bind(result.map(serde_json::to_string).transpose()?)
    .bind(error)
    .bind(id)
    .execute(db.pool())
    .await?;
    Ok(())
}

pub fn require_row<T>(row: Option<T>, what: &str) -> AppResult<T> {
    row.ok_or_else(|| AppError::NotFound(what.to_string()))
}
