"""Lightweight validation of the common event format (spec 5.5)."""

from __future__ import annotations

from typing import Any

REQUIRED_FIELDS = [
    "event_id",
    "schema_version",
    "timestamp",
    "session_id",
    "source",
    "event_type",
    "actor",
    "attributes",
    "privacy",
]

EVENT_TYPES = {
    "app.activated",
    "app.started",
    "app.stopped",
    "window.activated",
    "file.created",
    "file.modified",
    "file.deleted",
    "file.renamed",
    "file.moved",
    "session.started",
    "session.ended",
    "browser.navigation",
    "browser.download",
    "office.workbook.opened",
    "office.workbook.saved",
    "office.sheet.changed",
    "clipboard.copy_detected",
    "screen.snapshot_created",
    "agent.tool.started",
    "agent.tool.completed",
    "agent.task.completed",
}


def validate_event(event: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    for field in REQUIRED_FIELDS:
        if field not in event:
            errors.append(f"missing field: {field}")
    if event.get("schema_version") != "1.0":
        errors.append("unsupported schema_version")
    event_type = event.get("event_type")
    if event_type is not None and event_type not in EVENT_TYPES:
        errors.append(f"unknown event_type: {event_type}")
    if not isinstance(event.get("attributes"), dict):
        errors.append("attributes must be an object")
    return errors
