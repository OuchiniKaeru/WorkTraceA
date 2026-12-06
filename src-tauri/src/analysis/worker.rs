use crate::config::AppSettings;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::repository::{finish_analysis_run, record_analysis_run};
use crate::util::{new_id, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, Mutex};
use tokio::task::JoinHandle;

pub const PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Serialize)]
pub struct WorkerRequest {
    pub protocol_version: String,
    pub request_id: String,
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Deserialize)]
pub struct WorkerResponse {
    pub protocol_version: String,
    pub request_id: String,
    pub status: String,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct AnalysisOrchestrator {
    db: Database,
    settings: crate::config::AppSettings,
    cancel: mpsc::Sender<String>,
    running: std::sync::Arc<JoinHandle<()>>,
    cancel_rx: std::sync::Arc<Mutex<mpsc::Receiver<String>>>,
}

impl AnalysisOrchestrator {
    pub fn start(db: Database, settings: AppSettings) -> Self {
        let (cancel, rx) = mpsc::channel::<String>(64);
        let cancel_rx = std::sync::Arc::new(Mutex::new(rx));
        let task_rx = cancel_rx.clone();
        let cancel_db = db.clone();
        let running = tokio::spawn(async move {
            // Cancel requests are consumed and persisted; the actual worker task
            // checks the flag in analysis_runs before each long step.
            let db = cancel_db;
            let mut rx = task_rx.lock().await;
            while let Some(id) = rx.recv().await {
                let _ = sqlx::query("UPDATE analysis_runs SET cancel_requested=1 WHERE id=?")
                    .bind(id)
                    .execute(db.pool())
                    .await;
            }
        });
        Self {
            db,
            settings,
            cancel,
            running: std::sync::Arc::new(running),
            cancel_rx,
        }
    }

    pub fn shutdown(&self) {
        self.running.abort();
    }

    pub fn worker_path(&self) -> PathBuf {
        if let Some(path) = &self.settings.analysis.worker_path {
            return PathBuf::from(path);
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("analysis-worker/src/worktrace_worker/main.py")
    }

    /// The worker is always launched through uv; a system Python is not required.
    /// The bundled worker runs inside the analysis-worker project so its
    /// pyproject dependencies are honoured. Custom scripts outside that layout
    /// run in an ephemeral uv environment with Python 3.11.
    fn worker_command(script: &std::path::Path) -> (String, Vec<String>) {
        let script_text = script.to_string_lossy().into_owned();
        let project_dir = script
            .parent()
            .and_then(|package| package.parent())
            .and_then(|src_dir| src_dir.parent())
            .filter(|candidate| {
                candidate
                    .file_name()
                    .map(|name| name == "analysis-worker")
                    .unwrap_or(false)
            });
        if let Some(project_dir) = project_dir {
            (
                "uv".to_string(),
                vec![
                    "run".to_string(),
                    "--project".to_string(),
                    project_dir.to_string_lossy().into_owned(),
                    "python".to_string(),
                    "-X".to_string(),
                    "utf8".to_string(),
                    script_text,
                ],
            )
        } else {
            (
                "uv".to_string(),
                vec![
                    "run".to_string(),
                    "--no-project".to_string(),
                    "--python".to_string(),
                    "3.11".to_string(),
                    "python".to_string(),
                    "-X".to_string(),
                    "utf8".to_string(),
                    script_text,
                ],
            )
        }
    }

    /// Sends one JSONL request to the worker and returns its validated response.
    pub async fn call_worker(&self, method: &str, params: Value) -> AppResult<Value> {
        // The worker never opens SQLite: Rust supplies the analysis snapshot.
        let params = if params.get("events").is_none() {
            let mut enriched = params.clone();
            enriched["events"] = serde_json::to_value(load_events(&self.db).await?)?;
            enriched
        } else {
            params
        };
        let script = self.worker_path();
        if !script.exists() {
            return Err(AppError::Worker(format!(
                "Python worker not found at {}",
                script.display()
            )));
        }
        let (program, args) = Self::worker_command(&script);
        let mut child = tokio::process::Command::new(&program)
            .args(&args)
            // JSONL over stdio is UTF-8. Pinning the encoding here prevents
            // cp932-encoded Japanese responses on Japanese Windows locales.
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|err| {
                AppError::Worker(format!(
                    "failed to start analysis worker via uv (`{} {}`): {err}; ensure uv is installed and on PATH",
                    program,
                    args.join(" ")
                ))
            })?;

        let request = WorkerRequest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            request_id: new_id("req"),
            method: method.to_string(),
            params,
        };
        let mut stdin = child.stdin.take().ok_or_else(|| AppError::Worker("no stdin".into()))?;
        stdin.write_all(serde_json::to_string(&request)?.as_bytes()).await?;
        stdin.write_all(b"\n").await?;
        drop(stdin);

        let stdout = child.stdout.take().ok_or_else(|| AppError::Worker("no stdout".into()))?;
        let timeout = Duration::from_secs(self.settings.analysis.worker_timeout_seconds.max(5));
        let line = tokio::time::timeout(timeout, BufReader::new(stdout).lines().next_line())
            .await
            .map_err(|_| AppError::Timeout("analysis worker timed out".into()))??
            .ok_or_else(|| AppError::Worker("analysis worker produced no response".into()))?;
        let response: WorkerResponse = serde_json::from_str(&line)?;
        if response.protocol_version != PROTOCOL_VERSION || response.request_id != request.request_id {
            return Err(AppError::Worker("worker response protocol mismatch".into()));
        }
        if response.status != "success" {
            return Err(AppError::Worker(
                response.error.unwrap_or_else(|| "worker returned failure".to_string()),
            ));
        }
        Ok(response.result.unwrap_or(Value::Null))
    }

    pub async fn request_cancel(&self, run_id: &str) -> AppResult<()> {
        self.cancel.send(run_id.to_string()).await.map_err(|_| AppError::Cancelled)?;
        Ok(())
    }

    pub async fn is_cancelled(&self, run_id: &str) -> bool {
        let flag: Option<(i64,)> = sqlx::query_as("SELECT cancel_requested FROM analysis_runs WHERE id=?")
            .bind(run_id)
            .fetch_optional(self.db.pool())
            .await
            .ok()
            .flatten();
        flag.map(|(v,)| v != 0).unwrap_or(false)
    }

    pub async fn start_analysis(&self, analysis_type: &str, params: Value) -> AppResult<String> {
        let run_id = new_id("run");
        record_analysis_run(&self.db, &run_id, analysis_type, &params).await?;
        let orchestrator = self.clone();
        let task_run_id = run_id.clone();
        let run_type = analysis_type.to_string();
        tokio::spawn(async move {
            let method = match run_type.as_str() {
                "sessions" => "analyze.sessions",
                "patterns" => "analyze.patterns",
                "processes" => "analyze.processes",
                "automation" => "analyze.automation",
                "workflow_ir" => "build.workflow_ir",
                "all" => "analyze.processes",
                _ => {
                    let _ = finish_analysis_run(
                        &orchestrator.db,
                        &task_run_id,
                        "failed",
                        None,
                        Some(&format!("unknown analysis type: {run_type}")),
                    )
                    .await;
                    return;
                }
            };
            if orchestrator.is_cancelled(&task_run_id).await {
                let _ = finish_analysis_run(&orchestrator.db, &task_run_id, "cancelled", None, None).await;
                return;
            }
            match orchestrator.call_worker(method, params).await {
                Ok(result) => {
                    let status = if orchestrator.is_cancelled(&task_run_id).await { "cancelled" } else { "completed" };
                    let _ = finish_analysis_run(&orchestrator.db, &task_run_id, status, Some(&result), None).await;
                }
                Err(err) => {
                    let _ = finish_analysis_run(&orchestrator.db, &task_run_id, "failed", None, Some(&err.to_string())).await;
                    tracing::error!("analysis {task_run_id} failed: {err}");
                }
            }
        });
        Ok(run_id)
    }
}

async fn load_events(db: &Database) -> AppResult<Vec<crate::models::WorkEvent>> {
    use crate::repository::{EventRow, EVENT_COLUMNS};
    use futures::StreamExt;
    let sql = format!("SELECT {EVENT_COLUMNS} FROM events ORDER BY timestamp ASC LIMIT 50000");
    let mut stream = sqlx::query_as::<_, EventRow>(&sql).fetch(db.pool());
    let mut events = Vec::new();
    while let Some(row) = stream.next().await {
        events.push(row?.into_event()?);
    }
    Ok(events)
}

// Helper used by commands to build the analysis input range.
pub fn date_range(settings: &AppSettings, from: Option<String>, to: Option<String>) -> Value {
    let now = chrono::Utc::now();
    let default_from = (now - chrono::Duration::days(settings.analysis.date_range_days as i64))
        .format("%Y-%m-%d")
        .to_string();
    let default_to = now.format("%Y-%m-%d").to_string();
    serde_json::json!({
        "date_from": from.unwrap_or(default_from),
        "date_to": to.unwrap_or(default_to),
        "created_at": now_ms(),
    })
}
