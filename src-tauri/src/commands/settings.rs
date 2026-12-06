use crate::config::{load_settings, save_settings, AiProviderConfig, AppSettings, MonitorConfig};
use crate::error::{AppError, AppResult};
use crate::AppState;
use tauri::State;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn update_settings(state: State<'_, AppState>, settings: AppSettings) -> AppResult<()> {
    settings.validate()?;
    save_settings(&state.db, &settings).await?;
    *state.settings.write().await = settings;
    Ok(())
}

#[tauri::command]
pub async fn get_monitor_configs(state: State<'_, AppState>) -> AppResult<Vec<MonitorConfig>> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT config_json FROM monitor_configs ORDER BY id")
        .fetch_all(state.db.pool())
        .await?;
    rows.into_iter()
        .filter_map(|(json,)| serde_json::from_str(&json).ok())
        .collect::<Vec<_>>()
        .pipe(Ok)
}

#[tauri::command]
pub async fn update_monitor_configs(
    state: State<'_, AppState>,
    configs: Vec<MonitorConfig>,
) -> AppResult<()> {
    let mut tx = state.db.pool().begin().await?;
    for config in configs {
        if config.id.trim().is_empty() {
            return Err(AppError::InvalidConfig("monitor config id is required".into()));
        }
        sqlx::query(
            "INSERT INTO monitor_configs(id, name, enabled, config_json, updated_at) VALUES(?, ?, ?, ?, ?) \
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, enabled=excluded.enabled, \
             config_json=excluded.config_json, updated_at=excluded.updated_at",
        )
        .bind(&config.id)
        .bind(&config.name)
        .bind(config.enabled as i64)
        .bind(serde_json::to_string(&config)?)
        .bind(crate::util::now_ms())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[tauri::command]
pub async fn test_monitor_capabilities(state: State<'_, AppState>) -> AppResult<serde_json::Value> {
    let caps = state.recorder.capabilities().await;
    Ok(serde_json::json!({
        "capabilities": caps,
        "settings_valid": state.settings.read().await.validate().is_ok(),
    }))
}

#[tauri::command]
pub async fn save_ai_provider(
    state: State<'_, AppState>,
    provider: AiProviderConfig,
) -> AppResult<()> {
    provider.validate()?;
    sqlx::query(
        "INSERT INTO ai_providers(provider_id, display_name, enabled, config_json, updated_at) \
         VALUES(?, ?, ?, ?, ?) \
         ON CONFLICT(provider_id) DO UPDATE SET display_name=excluded.display_name, \
         enabled=excluded.enabled, config_json=excluded.config_json, updated_at=excluded.updated_at",
    )
    .bind(&provider.provider_id)
    .bind(&provider.display_name)
    .bind(provider.enabled as i64)
    .bind(serde_json::to_string(&provider)?)
    .bind(crate::util::now_ms())
    .execute(state.db.pool())
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn list_ai_providers(state: State<'_, AppState>) -> AppResult<Vec<AiProviderConfig>> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT config_json FROM ai_providers ORDER BY provider_id")
        .fetch_all(state.db.pool())
        .await?;
    rows.into_iter()
        .filter_map(|(json,)| serde_json::from_str(&json).ok())
        .collect::<Vec<_>>()
        .pipe(Ok)
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) }
}
impl<T> Pipe for T {}

// Kept for symmetry with config module; used by setup on first launch.
pub async fn ensure_default_settings(state: &AppState) -> AppResult<()> {
    load_settings(&state.db).await?;
    Ok(())
}
