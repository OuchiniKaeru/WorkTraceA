"""Provider-independent AI request/response envelope (spec 10.4.5)."""

from __future__ import annotations

from datetime import datetime, timezone
from typing import Any

PROTOCOL_VERSION = "1.0"

DEFAULT_INSTRUCTIONS = [
    "入力に存在しない事実を推測で補完しない",
    "観測事実と推定を区別する",
    "不明な点はunknownsへ記載する",
    "指定されたJSONスキーマに従って応答する",
]


def build_request(
    task_id: str,
    input_data: dict[str, Any],
    response_schema: str,
    request_id: str | None = None,
) -> dict[str, Any]:
    request_id = request_id or f"ai_{int(datetime.now(timezone.utc).timestamp() * 1000)}"
    return {
        "protocol_version": PROTOCOL_VERSION,
        "request_id": request_id,
        "task_id": task_id,
        "created_at": datetime.now(timezone.utc).isoformat(),
        "instructions": DEFAULT_INSTRUCTIONS,
        "input": input_data,
        "response_schema": response_schema,
    }


def validate_response(
    response: dict[str, Any], request: dict[str, Any], expected_task: str
) -> dict[str, Any]:
    if response.get("protocol_version") != PROTOCOL_VERSION:
        raise ValueError("protocol_version mismatch")
    if response.get("request_id") != request.get("request_id"):
        raise ValueError("request_id mismatch; response discarded")
    if response.get("task_id") != expected_task:
        raise ValueError("task_id mismatch; response discarded")
    if response.get("status") not in {"success", "partial", "failed"}:
        raise ValueError("invalid status")
    if response.get("status") == "failed":
        raise ValueError(f"AI task failed: {response.get('warnings')}")
    result = response.get("result")
    if not isinstance(result, dict):
        raise ValueError("response result must be an object")
    return result
