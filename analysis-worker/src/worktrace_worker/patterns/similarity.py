"""Sequence similarity that ignores volatile attributes such as file names and time."""

from __future__ import annotations

from difflib import SequenceMatcher
from typing import Any, Iterable


def signature(steps: Iterable[dict[str, Any] | str]) -> str:
    """Stable signature of an action sequence (filenames/timestamps excluded)."""
    parts = []
    for step in steps:
        if isinstance(step, str):
            parts.append(step)
        else:
            parts.append(str(step.get("action") or "unknown"))
    return "->".join(parts)


def sequence_similarity(left: list[str], right: list[str]) -> float:
    if not left and not right:
        return 1.0
    if not left or not right:
        return 0.0
    exact = SequenceMatcher(None, left, right).ratio()
    bag_sim = 0.0
    if set(left) or set(right):
        bag_sim = len(set(left) & set(right)) / len(set(left) | set(right))
    return round(0.7 * exact + 0.3 * bag_sim, 4)


def ngrams(sequence: list[str], n: int = 3) -> list[tuple[str, ...]]:
    if n <= 0 or len(sequence) < n:
        return []
    return [tuple(sequence[i : i + n]) for i in range(len(sequence) - n + 1)]
