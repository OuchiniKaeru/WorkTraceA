export type RecordingState = "stopped" | "recording" | "paused";

export interface RecorderStatus {
  status: RecordingState;
  session_id: string | null;
  started_at: number | null;
  last_event_at: number | null;
  dropped_events: number;
  watched_folders: number;
}

export interface MonitorCapabilities {
  active_window: boolean;
  process_info: boolean;
  file_watch: boolean;
  browser_events: boolean;
  office_events: boolean;
  screen_capture: boolean;
  clipboard_events: boolean;
  platform: string;
  notes: string[];
}

export interface WorkEvent {
  event_id: string;
  schema_version: string;
  timestamp: number;
  timestamp_iso: string;
  session_id: string;
  source: string;
  event_type: string;
  actor: { type: string; id: string | null };
  application: { name: string; process_name: string; process_id: number | null } | null;
  target: { type: string; path: string | null; extension: string | null; title: string | null } | null;
  attributes: Record<string, unknown>;
  privacy: { classification: string; masked: boolean };
}

export interface Page<T> {
  items: T[];
  total: number;
  offset: number;
  limit: number;
}

export interface DashboardSummary {
  recording_status: RecordingState;
  events_today: number;
  recording_minutes_today: number;
  sessions_today: number;
  process_count: number;
  automation_candidate_count: number;
  estimated_saving_hours: number;
  recent_processes: Array<{ id: string; name: string; frequency_count: number }>;
  recent_analyses: Array<{ id: string; analysis_type: string; started_at: number }>;
  capabilities: MonitorCapabilities;
  dropped_events: number;
}

export interface ProcessModel {
  id: string;
  name: string;
  description: string;
  frequency_count: number;
  avg_duration_ms: number | null;
  confidence: number;
  status: string;
  model: { steps?: ProcessStep[]; dfg?: Dfg };
  steps?: ProcessStep[];
  variants?: Array<{ signature: string; frequency_count: number }>;
}

export interface ProcessStep {
  step_id?: string;
  order: number;
  action: string;
  application: string | null;
  description: string;
  observed: boolean;
  confidence: number;
}

export interface Dfg {
  nodes: Array<{ id: string; count: number }>;
  edges: Array<{ source: string; target: string; count: number; probability: number; avg_duration_ms: number }>;
}

export interface Candidate {
  id: string;
  process_model_id: string;
  score: number;
  rank: string;
  score_details_json: string;
  recommendation_json: string;
  estimated_saving_ms: number | null;
  implementation_effort: string;
  status: string;
  created_at: number;
}

export interface ValidationReport {
  valid: boolean;
  errors: string[];
  warnings: string[];
  unsupported_nodes: string[];
  missing_config: string[];
  legacy_automation?: unknown;
}

export interface WorkflowIr {
  ir_version: string;
  workflow: {
    id: string;
    name: string;
    description: string;
    trigger: { type: string; schedule: string | null; timezone: string | null };
    nodes: Array<{ id: string; type: string; name: string; config: Record<string, unknown> }>;
    edges: Array<{ from: string; to: string; source_port: string; target_port: string }>;
  };
  requirements: Array<{ type: string; key: string | null; description: string }>;
  source_process_model_id: string | null;
  generated_at: string;
}

export interface SessionRow {
  id: string;
  started_at: number;
  ended_at: number | null;
  status: string;
  source: string;
  name: string | null;
  category: string | null;
  classification: string;
  confidence: number;
  excluded: boolean;
}

export interface AnalysisRun {
  id: string;
  analysis_type: string;
  started_at: number;
  finished_at: number | null;
  status: string;
  error_message: string | null;
}

export interface AppSettings {
  auto_start_recording: boolean;
  watched_folders: Array<{ path: string; recursive: boolean; enabled: boolean }>;
  excluded_apps: string[];
  excluded_folders: string[];
  excluded_extensions: string[];
  idle_timeout_ms: number;
  event_batch_size: number;
  event_flush_ms: number;
  queue_capacity: number;
  privacy: {
    store_window_titles: boolean;
    mask_window_titles: boolean;
    mask_paths: boolean;
    mask_emails: boolean;
    external_ai_enabled: boolean;
    ai_input_preview_required: boolean;
    screen_capture_enabled: boolean;
    clipboard_events_enabled: boolean;
    retention_days: number;
  };
  analysis: {
    date_range_days: number;
    similarity_threshold: number;
    min_repetitions: number;
    auto_ai_analysis: boolean;
  };
  ai: { enabled: boolean; default_provider_id: string | null; preview_required: boolean };
  triga: { enabled: boolean; schema_version: string; require_human_approval: boolean };
}

export interface AppError {
  code: string;
  message: string;
}
