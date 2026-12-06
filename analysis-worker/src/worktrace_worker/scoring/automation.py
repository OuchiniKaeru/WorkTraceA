"""Automation potential scoring (spec section 11)."""

from __future__ import annotations

from typing import Any

WEIGHTS = {
    "frequency": 0.20,
    "stability": 0.20,
    "structured_data": 0.15,
    "integration": 0.15,
    "low_judgment": 0.10,
    "low_exception": 0.10,
    "impact": 0.10,
}


def _clamp(value: float) -> float:
    return max(0.0, min(100.0, value))


def score_automation(model: dict[str, Any], statistics: dict[str, Any] | None = None) -> dict[str, Any]:
    statistics = statistics or {}
    frequency = float(model.get("frequency_count") or statistics.get("monthly_frequency") or 1)
    confidence = float(model.get("confidence") or 0.5)
    steps = model.get("steps") or []
    actions = {str(step.get("action") or "") for step in steps}
    variants = model.get("variants") or []
    max_variant_frequency = max(
        [int(v.get("frequency_count") or 0) for v in variants] or [0]
    )
    total_frequency = max(1, int(model.get("frequency_count") or 1))

    frequency_score = _clamp(frequency * 10.0)
    stability = _clamp(confidence * 100.0)
    structured = 75.0 if actions & {"data.prepare", "python.script", "office.edit"} else 45.0
    integration = 60.0 if actions & {"command.execute", "file.move", "file.create"} else 40.0
    judgment = float(statistics.get("judgment_ratio", 0.3))
    low_judgment = _clamp((1.0 - judgment) * 100.0)
    low_exception = _clamp((max_variant_frequency / total_frequency) * 100.0)
    impact = _clamp(float(statistics.get("impact_score", 65.0)))

    details = {
        "frequency": round(frequency_score, 2),
        "stability": round(stability, 2),
        "structured_data": round(structured, 2),
        "integration": round(integration, 2),
        "low_judgment": round(low_judgment, 2),
        "low_exception": round(low_exception, 2),
        "impact": round(impact, 2),
    }
    score = round(sum(details[key] * weight for key, weight in WEIGHTS.items()), 2)
    return {
        "score": score,
        "rank": rank_score(score),
        "score_details": details,
        "implementation_effort": "low" if score >= 80 else ("medium" if score >= 50 else "high"),
        "recommendation": {
            "method": "workflow_automation",
            "human_review_required": True,
            "missing_information": [
                "対象フォルダ・入力データの場所",
                "システムへの認証方法（WorkTrace Aには保存しない）",
            ],
            "risk": "外部への副作用を伴うノードは人間の承認を必須とする",
        },
    }


def rank_score(score: float) -> str:
    if score >= 80:
        return "A"
    if score >= 65:
        return "B"
    if score >= 45:
        return "C"
    return "D"


def estimate_saving(
    average_manual_duration_ms: int,
    monthly_frequency: int,
    average_automation_duration_ms: int = 0,
    monthly_human_review_ms: int = 0,
    monthly_maintenance_ms: int = 0,
) -> dict[str, Any]:
    manual = average_manual_duration_ms * monthly_frequency
    automated = (
        average_automation_duration_ms * monthly_frequency
        + monthly_human_review_ms
        + monthly_maintenance_ms
    )
    return {
        "monthly_manual_time_ms": manual,
        "monthly_automation_time_ms": automated,
        "monthly_saving_ms": manual - automated,
        "confidence": 0.5,
    }
