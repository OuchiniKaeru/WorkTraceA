"""Process model construction from session event sequences."""

from __future__ import annotations

from collections import Counter, defaultdict
from statistics import mean
from typing import Any

from ..patterns.similarity import sequence_similarity, signature
from .actions import action_label, normalize_action
from .dfg import build_dfg


def _application(event: dict[str, Any]) -> str:
    app = event.get("application") or {}
    return str(app.get("name") or app.get("process_name") or "")


def _steps(events: list[dict[str, Any]]) -> list[dict[str, Any]]:
    steps = []
    for event in sorted(events, key=lambda e: int(e.get("timestamp") or 0)):
        action = normalize_action(event)
        if action in {"window.focus", "app.close", "unknown"}:
            continue
        application = _application(event)
        steps.append(
            {
                "action": action,
                "application": application,
                "description": action_label(action, application),
                "confidence": 0.97,
                "observed": True,
                "event_type": event.get("event_type"),
                "timestamp": int(event.get("timestamp") or 0),
            }
        )
    return steps


def build_process_models(
    sessions: list[dict[str, Any]],
    similarity_threshold: float = 0.75,
    min_repetitions: int = 2,
) -> list[dict[str, Any]]:
    """Clusters session event sequences into repeatable process models."""
    sequences: list[tuple[str, list[dict[str, Any]]]] = []
    for session in sessions:
        events = session.get("events") or []
        steps = _steps(events)
        if len(steps) >= 2:
            sequences.append((str(session.get("id") or ""), steps))
    if not sequences:
        return []

    clusters: list[list[tuple[str, list[dict[str, Any]]]]] = []
    for session_id, steps in sequences:
        sig = signature(steps)
        placed = False
        for cluster in clusters:
            representative = cluster[0][1]
            if sequence_similarity(
                [step["action"] for step in steps],
                [step["action"] for step in representative],
            ) >= similarity_threshold or signature(representative) == sig:
                cluster.append((session_id, steps))
                placed = True
                break
        if not placed:
            clusters.append([(session_id, steps)])

    models: list[dict[str, Any]] = []
    for cluster in clusters:
        frequency = len(cluster)
        if frequency < max(1, min_repetitions):
            continue
        representative = cluster[0][1]
        action_counts: dict[str, Counter[str]] = defaultdict(Counter)
        for _, steps in cluster:
            for step in steps:
                action_counts[step["action"]][step["description"]] += 1
        steps_out = []
        for index, step in enumerate(representative):
            descriptions = action_counts[step["action"]]
            description = descriptions.most_common(1)[0][0] if descriptions else step["description"]
            confidence = min(
                0.99,
                step["confidence"] * (descriptions[description] / frequency),
            )
            steps_out.append(
                {
                    "step_id": f"step_{index + 1}",
                    "order": index + 1,
                    "action": step["action"],
                    "application": step["application"],
                    "description": description,
                    "observed": True,
                    "confidence": round(confidence, 3),
                    "event_type": step.get("event_type"),
                }
            )
        durations = [
            max(0, steps[-1]["timestamp"] - steps[0]["timestamp"])
            for _, steps in cluster
            if len(steps) >= 2
        ]
        avg_duration = int(mean(durations)) if durations else None
        variants = []
        variant_counts: Counter[str] = Counter(signature(steps) for _, steps in cluster)
        for sig, count in variant_counts.most_common(5):
            variants.append({"signature": sig, "frequency_count": count})
        model_id = f"proc_{abs(hash(signature(representative))) % 10**10}"
        models.append(
            {
                "id": model_id,
                "name": f"業務プロセス {model_id[-6:]}",
                "description": "観測された操作手順から自動生成された業務プロセス",
                "frequency_count": frequency,
                "average_duration_ms": avg_duration,
                "confidence": round(min(0.99, 0.6 + frequency * 0.05), 3),
                "source": "observed",
                "steps": steps_out,
                "variants": variants,
                "dfg": build_dfg([steps for _, steps in cluster]),
                "session_ids": [session_id for session_id, _ in cluster],
            }
        )
    models.sort(key=lambda model: -model["frequency_count"])
    return models
