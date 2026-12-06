"""WorkTrace A analysis worker entry point.

JSON Lines on stdin/stdout. Logs go to stderr only. The worker never opens the
SQLite database directly; Rust passes the analysis data in the request.
"""

from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

# Rust spawns this file directly, so absolute imports are used with an explicit path.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from worktrace_worker import __version__  # noqa: E402
from worktrace_worker.mining import build_process_models  # noqa: E402
from worktrace_worker.patterns import detect_patterns  # noqa: E402
from worktrace_worker.protocol import PROTOCOL_VERSION, ProtocolHandler, configure_stdio  # noqa: E402
from worktrace_worker.scoring import estimate_saving, score_automation  # noqa: E402
from worktrace_worker.sessions import estimate_sessions  # noqa: E402
from worktrace_worker.workflow import build_workflow_ir, to_triga_yaml  # noqa: E402

SUPPORTED_METHODS = [
    "worker.health",
    "analyze.sessions",
    "analyze.patterns",
    "analyze.processes",
    "analyze.automation",
    "build.workflow_ir",
    "worker.shutdown",
]


def _sessions_from_params(params: dict[str, Any]) -> list[dict[str, Any]]:
    events = params.get("events") or []
    gap_ms = int(params.get("session_gap_ms") or 10 * 60 * 1000)
    sessions = estimate_sessions(events, gap_ms=gap_ms)
    events_by_id = {
        str(event.get("event_id") or event.get("id") or ""): event for event in events
    }
    for session in sessions:
        session["events"] = [
            events_by_id[event_id]
            for event_id in session.get("event_ids") or []
            if event_id in events_by_id
        ]
    return sessions


def register_handlers(handler: ProtocolHandler) -> None:
    def health(_request_id: str, _params: dict[str, Any]) -> dict[str, Any]:
        return {
            "status": "ok",
            "version": __version__,
            "protocol_version": PROTOCOL_VERSION,
            "methods": SUPPORTED_METHODS,
        }

    def analyze_sessions(_request_id: str, params: dict[str, Any]) -> dict[str, Any]:
        sessions = _sessions_from_params(params)
        return {
            "sessions": [
                {key: value for key, value in session.items() if key != "events"}
                for session in sessions
            ],
            "session_count": len(sessions),
        }

    def analyze_patterns(_request_id: str, params: dict[str, Any]) -> dict[str, Any]:
        sessions = _sessions_from_params(params)
        return detect_patterns(
            sessions,
            min_repetitions=int(params.get("min_repetitions") or 3),
            similarity_threshold=float(params.get("similarity_threshold") or 0.75),
        )

    def analyze_processes(_request_id: str, params: dict[str, Any]) -> dict[str, Any]:
        sessions = _sessions_from_params(params)
        models = build_process_models(
            sessions,
            similarity_threshold=float(params.get("similarity_threshold") or 0.75),
            min_repetitions=int(params.get("min_repetitions") or 2),
        )
        return {
            "process_models": models,
            "process_count": len(models),
            "session_count": len(sessions),
            "event_count": len(params.get("events") or []),
            "normalization_rules_version": "1.0",
        }

    def analyze_automation(_request_id: str, params: dict[str, Any]) -> dict[str, Any]:
        model = params.get("process_model") or {}
        result = score_automation(model, params.get("statistics") or {})
        duration = int(model.get("average_duration_ms") or 0)
        frequency = int(model.get("frequency_count") or 0)
        result["saving"] = estimate_saving(duration, frequency)
        result["estimated_saving_ms"] = result["saving"]["monthly_saving_ms"]
        return result

    def build_ir(_request_id: str, params: dict[str, Any]) -> dict[str, Any]:
        model = params.get("process_model") or {}
        ir = build_workflow_ir(model)
        if params.get("include_yaml"):
            yaml_text, report = to_triga_yaml(ir)
            return {"ir": ir, "yaml": yaml_text, "validation": report}
        return {"ir": ir}

    def shutdown(_request_id: str, _params: dict[str, Any]) -> dict[str, Any]:
        handler.shutdown_requested = True
        return {"status": "shutting_down"}

    handler.register("worker.health", health)
    handler.register("analyze.sessions", analyze_sessions)
    handler.register("analyze.patterns", analyze_patterns)
    handler.register("analyze.processes", analyze_processes)
    handler.register("analyze.automation", analyze_automation)
    handler.register("build.workflow_ir", build_ir)
    handler.register("worker.shutdown", shutdown)


def main() -> None:
    configure_stdio()
    handler = ProtocolHandler()
    register_handlers(handler)
    print(f"worktrace-worker {__version__} ready", file=sys.stderr)
    handler.serve()


if __name__ == "__main__":
    main()
