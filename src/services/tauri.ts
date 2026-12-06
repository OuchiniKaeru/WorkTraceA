import { invoke } from "@tauri-apps/api/core";
import type {
  AnalysisRun,
  AppSettings,
  Candidate,
  DashboardSummary,
  Page,
  ProcessModel,
  RecorderStatus,
  SessionRow,
  ValidationReport,
  WorkEvent,
  WorkflowIr,
} from "../types";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Returns a safe fallback when running the UI outside Tauri (browser dev). */
async function call<T>(command: string, args: Record<string, unknown> = {}, fallback: T): Promise<T> {
  if (!isTauri) return fallback;
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    console.warn(`[WorkTrace A] ${command} failed`, error);
    throw error;
  }
}

// Tauri v2 maps Rust snake_case command parameters to camelCase JS keys
// (analysis_type -> analysisType, process_model_id -> processModelId).
// Nested DTO objects keep their serde field names (snake_case).
export const api = {
  recorderStatus: () => call<RecorderStatus>("recorder_status", {}, {
    status: "stopped",
    session_id: null,
    started_at: null,
    last_event_at: null,
    dropped_events: 0,
    watched_folders: 0,
  }),
  recorderStart: () => call<RecorderStatus>("recorder_start", {}, { status: "recording", session_id: null, started_at: null, last_event_at: null, dropped_events: 0, watched_folders: 0 }),
  recorderPause: () => call<RecorderStatus>("recorder_pause", {}, { status: "paused", session_id: null, started_at: null, last_event_at: null, dropped_events: 0, watched_folders: 0 }),
  recorderResume: () => call<RecorderStatus>("recorder_resume", {}, { status: "recording", session_id: null, started_at: null, last_event_at: null, dropped_events: 0, watched_folders: 0 }),
  recorderStop: () => call<RecorderStatus>("recorder_stop", {}, { status: "stopped", session_id: null, started_at: null, last_event_at: null, dropped_events: 0, watched_folders: 0 }),

  dashboard: () => call<DashboardSummary>("get_dashboard_summary", {}, {
    recording_status: "stopped",
    events_today: 0,
    recording_minutes_today: 0,
    sessions_today: 0,
    process_count: 0,
    automation_candidate_count: 0,
    estimated_saving_hours: 0,
    recent_processes: [],
    recent_analyses: [],
    capabilities: { active_window: false, process_info: false, file_watch: false, browser_events: false, office_events: false, screen_capture: false, clipboard_events: false, platform: "browser", notes: [] },
    dropped_events: 0,
  }),

  events: (offset = 0, limit = 100) =>
    call<Page<WorkEvent>>("list_events", { query: { offset, limit } }, { items: [], total: 0, offset, limit }),
  sessions: (offset = 0, limit = 100) =>
    call<Page<SessionRow>>("list_sessions", { offset, limit }, { items: [], total: 0, offset, limit }),

  processes: () => call<Page<ProcessModel>>("list_process_models", { offset: 0, limit: 100 }, { items: [], total: 0, offset: 0, limit: 100 }),
  process: (id: string) => call<ProcessModel>("get_process_model", { id }, { id, name: "", description: "", frequency_count: 0, avg_duration_ms: null, confidence: 0, status: "", model: {} }),
  analyzeProcesses: () => call<number>("analyze_processes", { dateFrom: null, dateTo: null }, 0),

  candidates: () => call<Page<Candidate>>("list_automation_candidates", { offset: 0, limit: 100 }, { items: [], total: 0, offset: 0, limit: 100 }),
  analyzeCandidate: (processModelId: string) => call<string>("analyze_automation_candidate", { processModelId, dateFrom: null, dateTo: null }, ""),
  candidateStatus: (id: string, status: string) => call<void>("update_candidate_status", { id, status }, undefined),

  generateIr: (processModelId: string) => call<WorkflowIr>("generate_workflow_ir", { processModelId }, {
    ir_version: "1.0",
    workflow: { id: "", name: "", description: "", trigger: { type: "manual", schedule: null, timezone: null }, nodes: [], edges: [] },
    requirements: [],
    source_process_model_id: null,
    generated_at: "",
  }),
  validateIr: (ir: WorkflowIr) => call<ValidationReport>("validate_workflow_ir", { ir }, { valid: false, errors: [], warnings: [], unsupported_nodes: [], missing_config: [] }),
  exportYaml: (ir: WorkflowIr) => call<{ yaml: string; validation: ValidationReport }>("export_triga_yaml", { ir, draftId: null }, { yaml: "", validation: { valid: false, errors: [], warnings: [], unsupported_nodes: [], missing_config: [] } }),

  analysisRuns: () => call<Page<AnalysisRun>>("list_analysis_runs", { offset: 0, limit: 50 }, { items: [], total: 0, offset: 0, limit: 50 }),
  startAnalysis: (analysisType: string) => call<string>("start_analysis", { analysisType, dateFrom: null, dateTo: null }, ""),
  cancelAnalysis: (id: string) => call<void>("cancel_analysis", { id }, undefined),

  settings: () => call<AppSettings>("get_settings", {}, {
    auto_start_recording: false,
    watched_folders: [],
    excluded_apps: [],
    excluded_folders: [],
    excluded_extensions: [],
    idle_timeout_ms: 600000,
    event_batch_size: 100,
    event_flush_ms: 2000,
    queue_capacity: 10000,
    privacy: { store_window_titles: true, mask_window_titles: true, mask_paths: true, mask_emails: true, external_ai_enabled: false, ai_input_preview_required: true, screen_capture_enabled: false, clipboard_events_enabled: false, retention_days: 90 },
    analysis: { date_range_days: 30, similarity_threshold: 0.75, min_repetitions: 3, auto_ai_analysis: false },
    ai: { enabled: false, default_provider_id: null, preview_required: true },
    triga: { enabled: true, schema_version: "1.0", require_human_approval: true },
  }),
  saveSettings: (settings: AppSettings) => call<void>("update_settings", { settings }, undefined),

  exportEvents: (format: string, outputPath: string) => call<number>("export_events", { format, outputPath, query: { offset: 0, limit: 100000 } }, 0),
};
