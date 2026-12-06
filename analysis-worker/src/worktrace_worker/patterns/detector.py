"""Repeated work pattern detection using signatures, n-grams and similarity."""

from __future__ import annotations

from collections import Counter, defaultdict
from typing import Any

from ..mining.actions import normalize_action
from .similarity import ngrams, sequence_similarity, signature


def detect_patterns(
    sessions: list[dict[str, Any]],
    min_repetitions: int = 3,
    similarity_threshold: float = 0.75,
    ngram_size: int = 3,
) -> dict[str, Any]:
    sequences: list[dict[str, Any]] = []
    for session in sessions:
        events = session.get("events") or []
        actions = [
            normalize_action(event)
            for event in sorted(events, key=lambda e: int(e.get("timestamp") or 0))
        ]
        actions = [a for a in actions if a not in {"window.focus", "unknown"}]
        if len(actions) >= 2:
            sequences.append(
                {
                    "session_id": session.get("id"),
                    "actions": actions,
                    "signature": signature(actions),
                }
            )

    signature_counts = Counter(item["signature"] for item in sequences)
    repeated = [
        {"signature": sig, "frequency": count, "type": "exact"}
        for sig, count in signature_counts.most_common()
        if count >= min_repetitions
    ]

    gram_occurrences: dict[tuple[str, ...], list[str]] = defaultdict(list)
    for item in sequences:
        for gram in set(ngrams(item["actions"], ngram_size)):
            gram_occurrences[gram].append(str(item["session_id"]))
    gram_patterns = [
        {
            "signature": "->".join(gram),
            "frequency": len(session_ids),
            "type": "ngram",
            "session_ids": session_ids,
        }
        for gram, session_ids in gram_occurrences.items()
        if len(session_ids) >= min_repetitions
    ]
    gram_patterns.sort(key=lambda item: -item["frequency"])

    clusters: list[list[dict[str, Any]]] = []
    for item in sequences:
        for cluster in clusters:
            representative = cluster[0]["actions"]
            if sequence_similarity(item["actions"], representative) >= similarity_threshold:
                cluster.append(item)
                break
        else:
            clusters.append([item])
    similar_patterns = [
        {
            "signature": cluster[0]["signature"],
            "frequency": len(cluster),
            "type": "similar",
            "avg_similarity": round(
                sum(
                    sequence_similarity(item["actions"], cluster[0]["actions"])
                    for item in cluster
                )
                / len(cluster),
                4,
            ),
        }
        for cluster in clusters
        if len(cluster) >= min_repetitions
    ]

    return {
        "pattern_count": len(repeated) + len(gram_patterns) + len(similar_patterns),
        "exact_patterns": repeated[:20],
        "ngram_patterns": gram_patterns[:20],
        "similar_patterns": similar_patterns[:20],
        "analyzed_sessions": len(sequences),
    }
