use crate::error::{AppError, AppResult};
use crate::database::Database;
use serde::{Deserialize, Serialize};

pub const SETTINGS_KEY: &str = "app_settings";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderConfig {
    pub path: String,
    pub recursive: bool,
    pub enabled: bool,
}

impl Default for FolderConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            recursive: true,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacySettings {
    pub store_window_titles: bool,
    pub mask_window_titles: bool,
    pub mask_paths: bool,
    pub mask_emails: bool,
    pub external_ai_enabled: bool,
    pub ai_input_preview_required: bool,
    pub screen_capture_enabled: bool,
    pub clipboard_events_enabled: bool,
    pub retention_days: u32,
    pub sensitive_apps: Vec<String>,
    pub sensitive_title_patterns: Vec<String>,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            store_window_titles: true,
            mask_window_titles: true,
            mask_paths: true,
            mask_emails: true,
            external_ai_enabled: false,
            ai_input_preview_required: true,
            screen_capture_enabled: false,
            clipboard_events_enabled: false,
            retention_days: 90,
            sensitive_apps: vec![
                "password".to_string(),
                "vault".to_string(),
                "keypass".to_string(),
            ],
            sensitive_title_patterns: vec![
                "password".to_string(),
                "パスワード".to_string(),
                "認証".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisSettings {
    pub date_range_days: u32,
    pub session_gap_ms: u64,
    pub similarity_threshold: f64,
    pub min_repetitions: u32,
    pub auto_ai_analysis: bool,
    pub ai_provider_id: Option<String>,
    pub worker_path: Option<String>,
    pub worker_timeout_seconds: u64,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            date_range_days: 30,
            session_gap_ms: 600_000,
            similarity_threshold: 0.75,
            min_repetitions: 3,
            auto_ai_analysis: false,
            ai_provider_id: None,
            worker_path: None,
            worker_timeout_seconds: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TrigASettings {
    pub enabled: bool,
    pub output_dir: Option<String>,
    pub schema_version: String,
    pub require_human_approval: bool,
}

impl Default for TrigASettings {
    fn default() -> Self {
        Self {
            enabled: true,
            output_dir: None,
            schema_version: "1.0".to_string(),
            require_human_approval: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub enabled: bool,
    pub default_provider_id: Option<String>,
    pub preview_required: bool,
    pub max_concurrent_jobs: u32,
    pub timeout_seconds: u64,
    pub retry_count: u32,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            default_provider_id: None,
            preview_required: true,
            max_concurrent_jobs: 1,
            timeout_seconds: 600,
            retry_count: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub auto_start_recording: bool,
    pub watched_folders: Vec<FolderConfig>,
    pub excluded_apps: Vec<String>,
    pub excluded_folders: Vec<String>,
    pub excluded_extensions: Vec<String>,
    pub idle_timeout_ms: u64,
    pub event_batch_size: usize,
    pub event_flush_ms: u64,
    pub queue_capacity: usize,
    pub max_file_size_bytes: u64,
    pub exclude_temp_files: bool,
    pub privacy: PrivacySettings,
    pub analysis: AnalysisSettings,
    pub triga: TrigASettings,
    pub ai: AiSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_start_recording: false,
            watched_folders: Vec::new(),
            excluded_apps: Vec::new(),
            excluded_folders: Vec::new(),
            excluded_extensions: vec![".tmp".to_string(), ".crdownload".to_string()],
            idle_timeout_ms: 600_000,
            event_batch_size: 100,
            event_flush_ms: 2_000,
            queue_capacity: 10_000,
            max_file_size_bytes: 100 * 1024 * 1024,
            exclude_temp_files: true,
            privacy: PrivacySettings::default(),
            analysis: AnalysisSettings::default(),
            triga: TrigASettings::default(),
            ai: AiSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> AppResult<()> {
        if self.event_batch_size == 0 || self.event_batch_size > 100_000 {
            return Err(AppError::InvalidConfig("event_batch_size must be 1..=100000".into()));
        }
        if self.queue_capacity < 100 || self.queue_capacity > 1_000_000 {
            return Err(AppError::InvalidConfig("queue_capacity must be 100..=1000000".into()));
        }
        if self.idle_timeout_ms < 1_000 || self.idle_timeout_ms > 86_400_000 {
            return Err(AppError::InvalidConfig("idle_timeout_ms out of range".into()));
        }
        if !(0.0..=1.0).contains(&self.analysis.similarity_threshold) {
            return Err(AppError::InvalidConfig("similarity_threshold must be 0..=1".into()));
        }
        if self.privacy.retention_days > 3650 {
            return Err(AppError::InvalidConfig("retention_days out of range".into()));
        }
        for folder in &self.watched_folders {
            if folder.path.trim().is_empty() {
                return Err(AppError::InvalidConfig("watched folder path is empty".into()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub target_apps: Vec<String>,
    pub excluded_apps: Vec<String>,
    pub watched_folders: Vec<FolderConfig>,
    pub excluded_folders: Vec<String>,
    pub exclude_temp_files: bool,
    pub max_file_size_bytes: u64,
    pub network_drives: String,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Default monitor".to_string(),
            enabled: true,
            target_apps: Vec::new(),
            excluded_apps: Vec::new(),
            watched_folders: Vec::new(),
            excluded_folders: Vec::new(),
            exclude_temp_files: true,
            max_file_size_bytes: 100 * 1024 * 1024,
            network_drives: "ignore".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiProviderConfig {
    pub provider_id: String,
    pub display_name: String,
    pub enabled: bool,
    pub program: String,
    pub args: Vec<String>,
    pub input_mode: String,
    pub input_argument: Option<String>,
    pub output_mode: String,
    pub output_file_argument: Option<String>,
    pub working_directory: Option<String>,
    pub timeout_seconds: u64,
    pub retry_count: u32,
    pub environment_allowlist: Vec<String>,
    pub tasks: Vec<String>,
}

impl Default for AiProviderConfig {
    fn default() -> Self {
        Self {
            provider_id: String::new(),
            display_name: String::new(),
            enabled: false,
            program: String::new(),
            args: Vec::new(),
            input_mode: "stdin".to_string(),
            input_argument: None,
            output_mode: "stdout_json".to_string(),
            output_file_argument: None,
            working_directory: None,
            timeout_seconds: 600,
            retry_count: 0,
            environment_allowlist: vec!["PATH".to_string(), "HOME".to_string(), "USERPROFILE".to_string()],
            tasks: Vec::new(),
        }
    }
}

impl AiProviderConfig {
    pub fn validate(&self) -> AppResult<()> {
        if self.provider_id.trim().is_empty() {
            return Err(AppError::InvalidConfig("provider_id is required".into()));
        }
        if self.program.trim().is_empty() {
            return Err(AppError::InvalidConfig("program is required".into()));
        }
        if !["stdin", "file_argument", "temp_file"].contains(&self.input_mode.as_str()) {
            return Err(AppError::InvalidConfig("unsupported input_mode".into()));
        }
        if !["stdout_json", "json_file"].contains(&self.output_mode.as_str()) {
            return Err(AppError::InvalidConfig("unsupported output_mode".into()));
        }
        if self.input_mode == "file_argument" && self.input_argument.is_none() {
            return Err(AppError::InvalidConfig("input_argument is required for file_argument".into()));
        }
        Ok(())
    }
}

pub async fn load_settings(db: &Database) -> AppResult<AppSettings> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value_json FROM app_settings WHERE key = ?")
        .bind(SETTINGS_KEY)
        .fetch_optional(db.pool())
        .await?;
    match row {
        Some((json,)) => {
            let settings: AppSettings = serde_json::from_str(&json)?;
            Ok(settings)
        }
        None => {
            let settings = AppSettings::default();
            save_settings(db, &settings).await?;
            Ok(settings)
        }
    }
}

pub async fn save_settings(db: &Database, settings: &AppSettings) -> AppResult<()> {
    settings.validate()?;
    let json = serde_json::to_string(settings)?;
    sqlx::query(
        "INSERT INTO app_settings(key, value_json, updated_at) VALUES(?, ?, ?) \
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )
    .bind(SETTINGS_KEY)
    .bind(json)
    .bind(crate::util::now_ms())
    .execute(db.pool())
    .await?;
    Ok(())
}
