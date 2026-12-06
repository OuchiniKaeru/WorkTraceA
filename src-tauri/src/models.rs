use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const EVENT_SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    Human,
    Agent,
    System,
}

impl Default for ActorType {
    fn default() -> Self {
        Self::Human
    }
}

impl ActorType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Agent => "agent",
            Self::System => "system",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "agent" => Self::Agent,
            "system" => Self::System,
            _ => Self::Human,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Actor {
    #[serde(rename = "type")]
    pub actor_type: ActorType,
    pub id: Option<String>,
}

impl Default for Actor {
    fn default() -> Self {
        Self {
            actor_type: ActorType::Human,
            id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApplicationInfo {
    pub name: String,
    pub process_name: String,
    pub process_id: Option<u32>,
    pub executable_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TargetInfo {
    #[serde(rename = "type")]
    pub target_type: String,
    pub path: Option<String>,
    pub extension: Option<String>,
    pub title: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyInfo {
    pub classification: String,
    pub masked: bool,
}

impl Default for PrivacyInfo {
    fn default() -> Self {
        Self {
            classification: "internal".to_string(),
            masked: false,
        }
    }
}

/// Common event format (spec section 5.5). Every event carries a schema version.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkEvent {
    pub event_id: String,
    pub schema_version: String,
    pub timestamp: i64,
    pub timestamp_iso: String,
    pub session_id: String,
    pub source: String,
    pub event_type: String,
    pub actor: Actor,
    pub application: Option<ApplicationInfo>,
    pub target: Option<TargetInfo>,
    pub attributes: serde_json::Value,
    pub privacy: PrivacyInfo,
}

impl WorkEvent {
    pub fn new(
        event_id: String,
        session_id: String,
        source: &str,
        event_type: &str,
        timestamp: i64,
    ) -> Self {
        Self {
            event_id,
            schema_version: EVENT_SCHEMA_VERSION.to_string(),
            timestamp,
            timestamp_iso: crate::util::to_iso_utc(timestamp),
            session_id,
            source: source.to_string(),
            event_type: event_type.to_string(),
            actor: Actor::default(),
            application: None,
            target: None,
            attributes: serde_json::json!({}),
            privacy: PrivacyInfo::default(),
        }
    }

    pub fn feature_key(&self) -> String {
        let app = self
            .application
            .as_ref()
            .map(|a| a.name.as_str())
            .unwrap_or("unknown");
        format!("{}:{}", app, self.event_type)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub offset: i64,
    pub limit: i64,
}

impl<T> Page<T> {
    pub fn new(items: Vec<T>, total: i64, offset: i64, limit: i64) -> Self {
        Self {
            items,
            total,
            offset,
            limit,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventQuery {
    pub offset: Option<i64>,
    pub limit: Option<i64>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub event_type: Option<String>,
    pub application: Option<String>,
    pub session_id: Option<String>,
}

impl Default for EventQuery {
    fn default() -> Self {
        Self {
            offset: Some(0),
            limit: Some(100),
            date_from: None,
            date_to: None,
            event_type: None,
            application: None,
            session_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingStatus {
    Stopped,
    Recording,
    Paused,
}

impl RecordingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Recording => "recording",
            Self::Paused => "paused",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MonitorCapabilities {
    pub active_window: bool,
    pub process_info: bool,
    pub file_watch: bool,
    pub browser_events: bool,
    pub office_events: bool,
    pub screen_capture: bool,
    pub clipboard_events: bool,
    pub platform: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SessionRow {
    pub id: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub status: String,
    pub source: String,
    pub name: Option<String>,
    pub category: Option<String>,
    pub classification: String,
    pub confidence: f64,
    pub excluded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventStatistics {
    pub total_events: i64,
    pub events_today: i64,
    pub by_type: HashMap<String, i64>,
    pub by_application: HashMap<String, i64>,
    pub recording_ms_today: i64,
}

impl Default for EventStatistics {
    fn default() -> Self {
        Self {
            total_events: 0,
            events_today: 0,
            by_type: HashMap::new(),
            by_application: HashMap::new(),
            recording_ms_today: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub recording_status: String,
    pub events_today: i64,
    pub recording_minutes_today: i64,
    pub sessions_today: i64,
    pub process_count: i64,
    pub automation_candidate_count: i64,
    pub estimated_saving_hours: f64,
    pub recent_processes: Vec<serde_json::Value>,
    pub recent_analyses: Vec<serde_json::Value>,
    pub capabilities: MonitorCapabilities,
    pub dropped_events: i64,
}
