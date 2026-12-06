"""Rule-based work session estimation (spec section 8.3)."""

from __future__ import annotations

from collections import Counter
from typing import Any

DEFAULT_GAP_MS = 10 * 60 * 1000
MIN_SESSION_EVENTS = 2


def _event_time(event: dict[str, Any]) -> int:
    value = event.get("timestamp")
    if isinstance(value, (int, float)):
        return int(value)
    return 0


def _application(event: dict[str, Any]) -> str:
    app = event.get("application") or {}
    return str(app.get("name") or app.get("process_name") or "").lower()


def _target(event: dict[str, Any]) -> str:
    target = event.get("target") or {}
    return str(target.get("path") or target.get("title") or target.get("url") or "").lower()


def _is_long_break(gap_ms: int) -> bool:
    return gap_ms >= 30 * 60 * 1000


def estimate_sessions(
    events: list[dict[str, Any]],
    gap_ms: int = DEFAULT_GAP_MS,
    merge_related: bool = True,
) -> list[dict[str, Any]]:
    """Splits ordered events into candidate sessions using idle gaps and affinity."""
    if not events:
        return []
    ordered = sorted(events, key=_event_time)
    groups: list[list[dict[str, Any]]] = [[ordered[0]]]
    for event in ordered[1:]:
        previous = groups[-1][-1]
        delta = _event_time(event) - _event_time(previous)
        same_app = _application(event) and _application(event) == _application(previous)
        same_target = _target(event) and _target(event) == _target(previous)
        related = merge_related and (same_app or same_target) and delta <= gap_ms * 3
        if delta <= gap_ms or related:
            groups[-1].append(event)
        else:
            groups.append([event])

    sessions: list[dict[str, Any]] = []
    previous_end: int | None = None
    for group in groups:
        start = _event_time(group[0])
        end = _event_time(group[-1])
        apps = Counter(_application(e) for e in group if _application(e))
        targets = Counter(
            _target(e).rsplit("/", 1)[-1] for e in group if _target(e)
        )
        affinity = 0.0
        if len(apps) >= 1:
            affinity += (apps.most_common(1)[0][1] / len(group)) * 0.6
        if targets:
            affinity += (targets.most_common(1)[0][1] / len(group)) * 0.4
        density = min(1.0, len(group) / max(1, (end - start) / 60_000))
        confidence = round(min(0.99, 0.45 + affinity * 0.35 + density * 0.2), 3)
        sessions.append(
            {
                "id": f"session_{start}_{end}",
                "started_at": start,
                "ended_at": max(end, start),
                "duration_ms": max(0, end - start),
                "event_count": len(group),
                "event_ids": [e.get("event_id") or e.get("id") for e in group],
                "applications": [name for name, _ in apps.most_common(5)],
                "confidence": confidence,
                "long_break_before": (
                    _is_long_break(start - previous_end)
                    if previous_end is not None
                    else False
                ),
                "classification": "classified" if len(group) >= MIN_SESSION_EVENTS and confidence >= 0.6 else "unclassified",
            }
        )
        previous_end = end
    return sessions
