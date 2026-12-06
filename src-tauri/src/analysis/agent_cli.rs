use crate::config::AiProviderConfig;
use crate::database::Database;
use crate::error::{AppError, AppResult};
use crate::privacy::PrivacyFilter;
use crate::util::{hash_string, new_id, now_ms};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

pub const AI_PROTOCOL_VERSION: &str = "1.0";

pub const DEFAULT_INSTRUCTIONS: &[&str] = &[
    "入力に存在しない事実を推測で補完しない",
    "観測事実と推定を区別する",
    "不明な点はunknownsへ記載する",
    "指定されたJSONスキーマに従って応答する",
];

#[derive(Clone)]
pub struct AiAgentAdapter {
    db: Database,
    privacy: PrivacyFilter,
}

impl AiAgentAdapter {
    pub fn new(db: Database, privacy: PrivacyFilter) -> Self {
        Self { db, privacy }
    }

    pub async fn load_provider(&self, provider_id: &str) -> AppResult<AiProviderConfig> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT config_json FROM ai_providers WHERE provider_id = ?")
                .bind(provider_id)
                .fetch_optional(self.db.pool())
                .await?;
        let json = row.ok_or_else(|| AppError::NotFound(format!("AI provider {provider_id}")))?.0;
        let provider: AiProviderConfig = serde_json::from_str(&json)?;
        provider.validate()?;
        Ok(provider)
    }

    pub async fn list_providers(&self) -> AppResult<Vec<AiProviderConfig>> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT config_json FROM ai_providers ORDER BY provider_id")
            .fetch_all(self.db.pool())
            .await?;
        rows.into_iter()
            .filter_map(|(json,)| serde_json::from_str(&json).ok())
            .collect::<Vec<_>>()
            .pipe(Ok)
    }

    /// Builds the provider-independent request envelope (spec section 10.4.5).
    pub fn build_request(
        &self,
        task_id: &str,
        input: Value,
        response_schema: &str,
    ) -> Value {
        let request_id = format!("ai_{}", now_ms());
        serde_json::json!({
            "protocol_version": AI_PROTOCOL_VERSION,
            "request_id": request_id,
            "task_id": task_id,
            "created_at": crate::util::to_iso_utc(now_ms()),
            "instructions": DEFAULT_INSTRUCTIONS,
            "input": self.privacy.sanitize_for_ai(&input),
            "response_schema": response_schema,
        })
    }

    /// Runs one AI task and returns the validated `result` object.
    pub async fn run_task(
        &self,
        provider_id: &str,
        task_id: &str,
        process_model_id: Option<&str>,
        input: Value,
        analysis_run_id: Option<&str>,
    ) -> AppResult<Value> {
        let provider = self.load_provider(provider_id).await?;
        if !provider.enabled {
            return Err(AppError::Agent(format!("provider {provider_id} is disabled")));
        }
        if !provider.tasks.is_empty() && !provider.tasks.iter().any(|t| t == task_id) {
            return Err(AppError::Agent(format!(
                "provider {provider_id} does not support task {task_id}"
            )));
        }
        let request = self.build_request(task_id, input, &format!("{task_id}.schema.json"));
        let job_id = new_id("aijob");
        let started = now_ms();
        let mut retry_count = 0u32;
        let mut last_error = String::new();

        for attempt in 0..=provider.retry_count {
            retry_count = attempt;
            let work_dir = temp_dir_for_job(&job_id);
            tokio::fs::create_dir_all(&work_dir).await?;
            let input_path = work_dir.join("input.json");
            let output_path = work_dir.join("output.json");
            tokio::fs::write(&input_path, serde_json::to_string_pretty(&request)?).await?;

            match self
                .execute_once(&provider, &request, &input_path, &output_path, &work_dir)
                .await
            {
                Ok(value) => {
                    let validated = validate_envelope(&value, &request, task_id)?;
                    let result = validated
                        .get("result")
                        .cloned()
                        .ok_or_else(|| AppError::Agent("response has no result".into()))?;
                    self.record_job(
                        &job_id,
                        &request,
                        task_id,
                        provider_id,
                        process_model_id,
                        analysis_run_id,
                        started,
                        "success",
                        Some(0),
                        retry_count,
                        &serde_json::json!({"valid": true}),
                        None,
                        &request,
                        &validated,
                    )
                    .await?;
                    let _ = tokio::fs::remove_dir_all(&work_dir).await;
                    return Ok(result);
                }
                Err(err) => {
                    last_error = err.to_string();
                    tracing::warn!("AI job {job_id} attempt {attempt} failed: {last_error}");
                }
            }
            let _ = tokio::fs::remove_dir_all(&work_dir).await;
            if attempt < provider.retry_count {
                tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
            }
        }

        self.record_job(
            &job_id,
            &request,
            task_id,
            provider_id,
            process_model_id,
            analysis_run_id,
            started,
            "failed",
            None,
            retry_count,
            &serde_json::json!({"valid": false}),
            Some(&last_error),
            &request,
            &Value::Null,

        )
        .await?;
        Err(AppError::Agent(last_error))
    }

    async fn execute_once(
        &self,
        provider: &AiProviderConfig,
        request: &Value,
        input_path: &Path,
        output_path: &Path,
        work_dir: &Path,
    ) -> AppResult<Value> {
        let mut args: Vec<String> = provider
            .args
            .iter()
            .map(|arg| {
                arg.replace("{prompt}", &request.to_string())
                    .replace("{input_file}", &input_path.to_string_lossy())
                    .replace("{output_file}", &output_path.to_string_lossy())
                    .replace("{workspace}", &work_dir.to_string_lossy())
                    .replace("{request_id}", request["request_id"].as_str().unwrap_or(""))
            })
            .collect();

        match provider.input_mode.as_str() {
            "file_argument" => {
                let flag = provider.input_argument.clone().unwrap_or_else(|| "--input".to_string());
                args.push(flag);
                args.push(input_path.to_string_lossy().into_owned());
            }
            "temp_file" => args.push(input_path.to_string_lossy().into_owned()),
            "stdin" => {}
            other => return Err(AppError::Agent(format!("unsupported input_mode: {other}"))),
        }

        let mut command = tokio::process::Command::new(&provider.program);
        command.args(&args);
        if let Some(dir) = &provider.working_directory {
            command.current_dir(dir.replace("{workspace}", &work_dir.to_string_lossy()));
        } else {
            command.current_dir(work_dir);
        }
        command.env_clear();
        for name in &provider.environment_allowlist {
            if let Ok(value) = std::env::var(name) {
                command.env(name, value);
            }
        }
        command
            .stdin(if provider.input_mode == "stdin" { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = command.spawn().map_err(|e| {
            AppError::Agent(format!("failed to start {}: {e}", provider.program))
        })?;
        if provider.input_mode == "stdin" {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(request.to_string().as_bytes()).await?;
                stdin.write_all(b"\n").await?;
            }
        }

        let timeout = Duration::from_secs(provider.timeout_seconds.max(5));
        let output = tokio::time::timeout(timeout, child.wait_with_output())
            .await
            .map_err(|_| AppError::Timeout("AI agent timed out".into()))??;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let excerpt: String = stderr.chars().take(500).collect();
            return Err(AppError::Agent(format!(
                "{} exited with {:?}: {}",
                provider.program,
                output.status.code(),
                self.privacy.mask_text(&excerpt)
            )));
        }

        let text = if provider.output_mode == "json_file" {
            tokio::fs::read_to_string(output_path).await?
        } else {
            String::from_utf8_lossy(&output.stdout).into_owned()
        };
        if text.len() > 1024 * 1024 {
            return Err(AppError::Agent("AI output exceeds size limit".into()));
        }
        extract_json_object(&text)
            .ok_or_else(|| AppError::Agent("no valid JSON object in AI output".into()))
            .and_then(|s| serde_json::from_str(&s).map_err(AppError::from))
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_job(
        &self,
        job_id: &str,
        request: &Value,
        task_id: &str,
        provider_id: &str,
        process_model_id: Option<&str>,
        analysis_run_id: Option<&str>,
        started: i64,
        status: &str,
        exit_code: Option<i32>,
        retry_count: u32,
        validation: &Value,
        error: Option<&str>,
        input: &Value,
        output: &Value,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO ai_jobs(id, request_id, task_id, provider_id, process_model_id, analysis_run_id, \
             started_at, finished_at, duration_ms, exit_code, status, retry_count, validation_json, \
             error_summary, input_hash, output_hash) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(job_id)
        .bind(request["request_id"].as_str().unwrap_or(""))
        .bind(task_id)
        .bind(provider_id)
        .bind(process_model_id)
        .bind(analysis_run_id)
        .bind(started)
        .bind(now_ms())
        .bind(now_ms().saturating_sub(started))
        .bind(exit_code)
        .bind(status)
        .bind(retry_count as i64)
        .bind(serde_json::to_string(validation)?)
        .bind(error)
        .bind(hash_string(&serde_json::to_string(input)?))
        .bind(hash_string(&serde_json::to_string(output)?))
        .execute(self.db.pool())
        .await?;
        Ok(())
    }
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}

fn temp_dir_for_job(job_id: &str) -> PathBuf {
    std::env::temp_dir()
        .join("worktrace-a-ai")
        .join(job_id.replace(':', "_"))
}

/// Extracts the first balanced JSON object from text that may contain logs.
pub fn extract_json_object(text: &str) -> Option<String> {
    let start = text.find('{')?;
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, byte) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(text[start..=offset].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

pub fn validate_envelope(value: &Value, request: &Value, expected_task: &str) -> AppResult<Value> {
    let obj = value.as_object().ok_or_else(|| AppError::Agent("response is not an object".into()))?;
    if obj.get("protocol_version").and_then(Value::as_str) != Some(AI_PROTOCOL_VERSION) {
        return Err(AppError::Agent("protocol_version mismatch".into()));
    }
    if obj.get("request_id").and_then(Value::as_str) != request["request_id"].as_str() {
        return Err(AppError::Agent("request_id mismatch; response discarded".into()));
    }
    if obj.get("task_id").and_then(Value::as_str) != Some(expected_task) {
        return Err(AppError::Agent("task_id mismatch; response discarded".into()));
    }
    match obj.get("status").and_then(Value::as_str) {
        Some("success") | Some("partial") => Ok(value.clone()),
        Some("failed") => Err(AppError::Agent(
            obj.get("warnings")
                .map(|w| w.to_string())
                .unwrap_or_else(|| "AI task failed".to_string()),
        )),
        _ => Err(AppError::Agent("invalid or missing status".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_from_noisy_stdout() {
        let text = "Running agent...\n{\"protocol_version\":\"1.0\"}\nDone";
        let json = extract_json_object(text).unwrap();
        assert_eq!(json, "{\"protocol_version\":\"1.0\"}");
    }

    #[test]
    fn rejects_mismatched_envelope() {
        let request = serde_json::json!({"request_id": "ai_1"});
        let response = serde_json::json!({
            "protocol_version": "1.0",
            "request_id": "ai_2",
            "task_id": "process_understanding",
            "status": "success",
        });
        assert!(validate_envelope(&response, &request, "process_understanding").is_err());
    }
}
