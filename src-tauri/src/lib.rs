mod analysis;
mod commands;
mod config;
mod database;
mod error;
mod event_pipeline;
mod exporter;
mod file_monitor;
mod models;
mod os;
mod privacy;
mod recorder;
mod repository;
mod session;
mod util;
mod workflow;

use analysis::AnalysisOrchestrator;
use config::{load_settings, AppSettings, AiProviderConfig};
use database::Database;
use error::AppResult;
use recorder::Recorder;
use std::sync::Arc;
use tauri::Manager;
use tokio::sync::RwLock;

pub struct AppState {
    pub db: Database,
    pub settings: Arc<RwLock<AppSettings>>,
    pub recorder: Arc<Recorder>,
    pub analysis: Arc<AnalysisOrchestrator>,
}

async fn initialize() -> AppResult<AppState> {
    let db = Database::connect("sqlite:worktrace.db").await?;
    db.migrate().await?;
    let settings = load_settings(&db).await?;
    let settings = Arc::new(RwLock::new(settings.clone()));
    let recorder = Arc::new(Recorder::new(db.clone(), settings.clone()));
    let analysis = Arc::new(AnalysisOrchestrator::start(db.clone(), settings.read().await.clone()));
    // Seed a safe, disabled NAMI-style provider template when none exists.
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ai_providers")
        .fetch_one(db.pool())
        .await?;
    if count.0 == 0 {
        let provider = AiProviderConfig {
            provider_id: "nami-local".to_string(),
            display_name: "NAMI CLI (local)".to_string(),
            enabled: false,
            program: "nami".to_string(),
            args: vec!["{prompt}".to_string(), "--no-session".to_string()],
            input_mode: "stdin".to_string(),
            input_argument: None,
            output_mode: "stdout_json".to_string(),
            output_file_argument: None,
            working_directory: Some("{workspace}".to_string()),
            timeout_seconds: 600,
            retry_count: 1,
            environment_allowlist: vec!["PATH".to_string(), "USERPROFILE".to_string(), "HOME".to_string()],
            tasks: vec![
                "process_understanding".to_string(),
                "process_classification".to_string(),
                "repetition_explanation".to_string(),
                "automation_advice".to_string(),
                "workflow_draft".to_string(),
            ],
        };
        sqlx::query(
            "INSERT INTO ai_providers(provider_id, display_name, enabled, config_json, updated_at) \
             VALUES(?, ?, ?, ?, ?)",
        )
        .bind(&provider.provider_id)
        .bind(&provider.display_name)
        .bind(0)
        .bind(serde_json::to_string(&provider)?)
        .bind(crate::util::now_ms())
        .execute(db.pool())
        .await?;
    }
    if settings.read().await.auto_start_recording {
        recorder.start().await?;
    }

    // Periodic retention cleanup; never deletes process aggregates unless configured.
    let retention_db = db.clone();
    let retention_settings = settings.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            let days = retention_settings.read().await.privacy.retention_days as i64;
            let cutoff = crate::util::now_ms() - days * 86_400_000;
            if let Err(err) = sqlx::query("DELETE FROM events WHERE timestamp < ?")
                .bind(cutoff)
                .execute(retention_db.pool())
                .await
            {
                tracing::warn!("retention cleanup failed: {err}");
            }
        }
    });

    Ok(AppState {
        db,
        settings,
        recorder,
        analysis,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = tauri::async_runtime::handle();
            let runtime = handle.inner();
            let state = runtime.block_on(initialize())?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::recorder_start,
            commands::recorder_pause,
            commands::recorder_resume,
            commands::recorder_stop,
            commands::recorder_status,
            commands::recorder_capabilities,
            commands::get_settings,
            commands::update_settings,
            commands::get_monitor_configs,
            commands::update_monitor_configs,
            commands::test_monitor_capabilities,
            commands::save_ai_provider,
            commands::list_ai_providers,
            commands::list_events,
            commands::get_event,
            commands::get_event_statistics,
            commands::delete_events,
            commands::export_events,
            commands::import_agent_events,
            commands::list_sessions,
            commands::get_session,
            commands::merge_sessions,
            commands::split_session,
            commands::update_session_classification,
            commands::list_process_models,
            commands::get_process_model,
            commands::update_process_model,
            commands::archive_process_model,
            commands::analyze_processes,
            commands::list_automation_candidates,
            commands::get_automation_candidate,
            commands::analyze_automation_candidate,
            commands::update_candidate_status,
            commands::generate_workflow_ir,
            commands::validate_workflow_ir,
            commands::export_triga_yaml,
            commands::list_workflow_drafts,
            commands::start_analysis,
            commands::get_analysis_status,
            commands::cancel_analysis,
            commands::list_analysis_runs,
            commands::preview_ai_input,
            commands::run_ai_task,
            commands::get_dashboard_summary,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WorkTrace A");
}
