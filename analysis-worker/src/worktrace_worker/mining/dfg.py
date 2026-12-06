"""Directly-Follows Graph with transition statistics (spec 9.4)."""

from __future__ import annotations

from collections import defaultdict
from statistics import mean
from typing import Any


def build_dfg(sequences: list[list[dict[str, Any]]]) -> dict[str, Any]:
    """Builds a DFG from step sequences. Each step has action and timestamp."""
    edges: dict[tuple[str, str], list[int]] = defaultdict(list)
    node_counts: dict[str, int] = defaultdict(int)

    for sequence in sequences:
        for index, step in enumerate(sequence):
            action = str(step.get("action") or "unknown")
            node_counts[action] += 1
            if index + 1 < len(sequence):
                next_action = str(sequence[index + 1].get("action") or "unknown")
                current = int(step.get("timestamp") or 0)
                following = int(sequence[index + 1].get("timestamp") or 0)
                edges[(action, next_action)].append(max(0, following - current))

    total_transitions = sum(len(values) for values in edges.values())
    result_nodes = [
        {"id": action, "count": count}
        for action, count in sorted(node_counts.items(), key=lambda item: -item[1])
    ]
    result_edges = []
    for (source, target), durations in sorted(
        edges.items(), key=lambda item: -len(item[1])
    ):
        count = len(durations)
        result_edges.append(
            {
                "source": source,
                "target": target,
                "count": count,
                "probability": round(count / total_transitions, 4) if total_transitions else 0.0,
                "avg_duration_ms": int(mean(durations)),
                "min_duration_ms": min(durations),
                "max_duration_ms": max(durations),
                "confidence": round(min(1.0, 0.5 + count / max(1, total_transitions)), 3),
            }
        )
    return {"nodes": result_nodes, "edges": result_edges}
