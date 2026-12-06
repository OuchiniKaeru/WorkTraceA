-- WorkTrace A initial schema (spec section 7)
-- All timestamps are UTC milliseconds since epoch unless noted otherwise.

CREATE TABLE IF NOT EXISTS app_settings (
    key          TEXT PRIMARY KEY,
    value_json   TEXT NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS monitor_configs (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    enabled      INTEGER NOT NULL DEFAULT 1,
    config_json  TEXT NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id           TEXT PRIMARY KEY,
    started_at   INTEGER NOT NULL,
    ended_at     INTEGER,
    status       TEXT NOT NULL,
    source       TEXT NOT NULL,
    name         TEXT,
    category     TEXT,
    classification TEXT NOT NULL DEFAULT 'unclassified',
    confidence   REAL NOT NULL DEFAULT 0.0,
    excluded     INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_started_at ON sessions(started_at);

CREATE TABLE IF NOT EXISTS applications (
    id              TEXT PRIMARY KEY,
    process_name    TEXT NOT NULL,
    display_name    TEXT NOT NULL,
    executable_path TEXT,
    category        TEXT,
    first_seen_at   INTEGER NOT NULL,
    last_seen_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS files (
    id              TEXT PRIMARY KEY,
    normalized_path TEXT NOT NULL,
    extension       TEXT,
    size_bytes      INTEGER,
    first_seen_at   INTEGER NOT NULL,
    last_seen_at    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_files_path ON files(normalized_path);

CREATE TABLE IF NOT EXISTS events (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL,
    timestamp       INTEGER NOT NULL,
    event_type      TEXT NOT NULL,
    source          TEXT NOT NULL,
    actor_type      TEXT NOT NULL,
    application_id  TEXT,
    application_json TEXT,
    actor_id        TEXT,
    target_type     TEXT,
    target_ref      TEXT,
    target_json     TEXT,
    attributes_json TEXT NOT NULL DEFAULT '{}',
    privacy_json    TEXT NOT NULL DEFAULT '{}',
    schema_version  TEXT NOT NULL,
    FOREIGN KEY(session_id) REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp);
CREATE INDEX IF NOT EXISTS idx_events_session_timestamp ON events(session_id, timestamp);
CREATE INDEX IF NOT EXISTS idx_events_type_timestamp ON events(event_type, timestamp);
CREATE INDEX IF NOT EXISTS idx_events_app_timestamp ON events(application_id, timestamp);

CREATE TABLE IF NOT EXISTS event_loss (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    observed_at  INTEGER NOT NULL,
    reason       TEXT NOT NULL,
    lost_count   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS process_instances (
    id               TEXT PRIMARY KEY,
    process_model_id TEXT,
    session_id       TEXT NOT NULL,
    started_at       INTEGER NOT NULL,
    ended_at         INTEGER,
    duration_ms      INTEGER,
    confidence       REAL NOT NULL DEFAULT 0.0,
    classification   TEXT NOT NULL DEFAULT 'unclassified'
);

CREATE TABLE IF NOT EXISTS process_models (
    id               TEXT PRIMARY KEY,
    name             TEXT NOT NULL,
    description      TEXT NOT NULL DEFAULT '',
    model_json       TEXT NOT NULL DEFAULT '{}',
    frequency_count  INTEGER NOT NULL DEFAULT 0,
    avg_duration_ms  INTEGER,
    confidence       REAL NOT NULL DEFAULT 0.0,
    status           TEXT NOT NULL DEFAULT 'discovered',
    source           TEXT NOT NULL DEFAULT 'observed',
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS process_steps (
    id               TEXT PRIMARY KEY,
    process_model_id TEXT NOT NULL,
    sequence_no      INTEGER NOT NULL,
    action_type      TEXT NOT NULL,
    application_name TEXT,
    description      TEXT NOT NULL DEFAULT '',
    event_type       TEXT,
    confidence       REAL NOT NULL DEFAULT 0.0,
    observed         INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY(process_model_id) REFERENCES process_models(id)
);
CREATE INDEX IF NOT EXISTS idx_steps_model ON process_steps(process_model_id, sequence_no);

CREATE TABLE IF NOT EXISTS process_variants (
    id               TEXT PRIMARY KEY,
    process_model_id TEXT NOT NULL,
    signature        TEXT NOT NULL,
    steps_json       TEXT NOT NULL DEFAULT '[]',
    frequency_count  INTEGER NOT NULL DEFAULT 0,
    avg_duration_ms  INTEGER,
    FOREIGN KEY(process_model_id) REFERENCES process_models(id)
);

CREATE TABLE IF NOT EXISTS automation_candidates (
    id                    TEXT PRIMARY KEY,
    process_model_id      TEXT NOT NULL,
    score                 REAL NOT NULL DEFAULT 0.0,
    rank                  TEXT NOT NULL DEFAULT 'D',
    score_details_json    TEXT NOT NULL DEFAULT '{}',
    recommendation_json   TEXT NOT NULL DEFAULT '{}',
    estimated_saving_ms   INTEGER,
    implementation_effort TEXT NOT NULL DEFAULT 'medium',
    status                TEXT NOT NULL DEFAULT 'proposed',
    created_at            INTEGER NOT NULL,
    FOREIGN KEY(process_model_id) REFERENCES process_models(id)
);

CREATE TABLE IF NOT EXISTS analysis_runs (
    id               TEXT PRIMARY KEY,
    analysis_type    TEXT NOT NULL,
    started_at       INTEGER NOT NULL,
    finished_at      INTEGER,
    status           TEXT NOT NULL DEFAULT 'queued',
    input_range_json TEXT NOT NULL DEFAULT '{}',
    result_json      TEXT,
    error_message    TEXT,
    cancel_requested INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_analysis_runs_started ON analysis_runs(started_at);

CREATE TABLE IF NOT EXISTS workflow_drafts (
    id               TEXT PRIMARY KEY,
    process_model_id TEXT NOT NULL,
    ir_json          TEXT NOT NULL DEFAULT '{}',
    target_system    TEXT NOT NULL DEFAULT 'trigA',
    yaml_text        TEXT,
    validation_json  TEXT NOT NULL DEFAULT '{}',
    status           TEXT NOT NULL DEFAULT 'draft',
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS agent_traces (
    id           TEXT PRIMARY KEY,
    session_id   TEXT,
    actor_id     TEXT NOT NULL DEFAULT '',
    task_id      TEXT,
    tool_name    TEXT,
    started_at   INTEGER NOT NULL,
    ended_at     INTEGER,
    success      INTEGER,
    approvals    INTEGER NOT NULL DEFAULT 0,
    error_type   TEXT,
    attributes_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS ai_providers (
    provider_id   TEXT PRIMARY KEY,
    display_name  TEXT NOT NULL,
    enabled       INTEGER NOT NULL DEFAULT 0,
    config_json   TEXT NOT NULL,
    updated_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_jobs (
    id             TEXT PRIMARY KEY,
    request_id     TEXT NOT NULL,
    task_id        TEXT NOT NULL,
    provider_id    TEXT NOT NULL,
    process_model_id TEXT,
    analysis_run_id  TEXT,
    started_at     INTEGER NOT NULL,
    finished_at    INTEGER,
    duration_ms    INTEGER,
    exit_code      INTEGER,
    status         TEXT NOT NULL DEFAULT 'queued',
    retry_count    INTEGER NOT NULL DEFAULT 0,
    validation_json TEXT NOT NULL DEFAULT '{}',
    error_summary  TEXT,
    input_hash     TEXT,
    output_hash    TEXT,
    cancel_requested INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS session_corrections (
    id           TEXT PRIMARY KEY,
    session_id   TEXT NOT NULL,
    correction   TEXT NOT NULL,
    created_at   INTEGER NOT NULL
);
