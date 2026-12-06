"""Workflow IR generation and validation (spec section 12)."""

from __future__ import annotations

import uuid
from datetime import datetime
from typing import Any

from .catalog import NODE_CATALOG, UNSUPPORTED_IR_TYPES

IR_VERSION = "1.0"

ACTION_MAP: dict[str, tuple[str, dict[str, Any]]] = {
    "app.open": ("notification.log", {"message": "アプリケーションを開く", "level": "info"}),
    "app.use": ("notification.log", {"message": "アプリケーションを操作する", "level": "info"}),
    "file.create": ("file.list", {"path": "CONFIG_REQUIRED", "recursive": False}),
    "file.edit": ("python.script", {"script": "GENERATE_REQUIRED"}),
    "file.move": ("file.move", {"source": "CONFIG_REQUIRED", "destination": "CONFIG_REQUIRED"}),
    "file.rename": ("file.move", {"source": "CONFIG_REQUIRED", "destination": "CONFIG_REQUIRED"}),
    "data.prepare": ("python.script", {"script": "GENERATE_REQUIRED"}),
    "python.script": ("python.script", {"script": "GENERATE_REQUIRED"}),
    "web.navigate": ("browser.navigate", {}),
    "command.execute": ("command.exec", {"program": "CONFIG_REQUIRED", "args": []}),
    "email.app_use": ("email.send", {}),
}


def build_workflow_ir(model: dict[str, Any]) -> dict[str, Any]:
    nodes: list[dict[str, Any]] = [
        {"id": "node_start", "type": "trigger.manual", "name": "開始", "config": {}}
    ]
    edges: list[dict[str, Any]] = []
    requirements: list[dict[str, Any]] = []
    previous = "node_start"
    for index, step in enumerate(model.get("steps") or [], start=1):
        action = str(step.get("action") or "unknown")
        node_type, config = ACTION_MAP.get(
            action, ("notification.log", {"message": f"未分類の操作: {action}"})
        )
        if node_type in UNSUPPORTED_IR_TYPES:
            requirements.append(
                {
                    "type": "unsupported_node",
                    "key": node_type,
                    "description": f"TrigAに未対応の操作: {step.get('description') or action}",
                }
            )
            continue
        node_id = f"node_{index:03}"
        edges.append(
            {
                "from": previous,
                "to": node_id,
                "source_port": "next",
                "target_port": "in",
            }
        )
        nodes.append(
            {
                "id": node_id,
                "type": node_type,
                "name": str(step.get("description") or action),
                "config": config,
            }
        )
        previous = node_id
        for key, value in config.items():
            if isinstance(value, str) and value in {"CONFIG_REQUIRED", "GENERATE_REQUIRED"}:
                requirements.append(
                    {
                        "type": "user_input",
                        "key": key,
                        "description": f"{step.get('description') or action} の {key} を設定してください",
                    }
                )

    edges.append(
        {
            "from": previous,
            "to": "node_end",
            "source_port": "next",
            "target_port": "in",
        }
    )
    nodes.append({"id": "node_end", "type": "flow.end", "name": "完了", "config": {}})
    requirements.append(
        {
            "type": "human_review",
            "description": "自動化前に生成結果と保存先を確認する",
        }
    )
    return {
        "ir_version": IR_VERSION,
        "workflow": {
            "id": f"draft_{uuid.uuid4().hex[:12]}",
            "name": str(model.get("name") or "名称未設定の業務"),
            "description": str(model.get("description") or ""),
            "trigger": {"type": "manual", "schedule": None, "timezone": None},
            "nodes": nodes,
            "edges": edges,
        },
        "requirements": requirements,
        "source_process_model_id": model.get("id"),
        "generated_at": datetime.now().astimezone().isoformat(),
        "generator": "WorkTrace A 1.0",
    }


def validate_ir(ir: dict[str, Any]) -> dict[str, Any]:
    errors: list[str] = []
    warnings: list[str] = []
    missing: list[str] = []
    unsupported: list[str] = []
    workflow = ir.get("workflow") or {}
    if ir.get("ir_version") != IR_VERSION:
        errors.append(f"unsupported ir_version: {ir.get('ir_version')}")
    if not ir.get("source_process_model_id"):
        errors.append("source_process_model_id is missing")
    if not workflow.get("id") or not workflow.get("name"):
        errors.append("workflow id and name are required")

    ids: set[str] = set()
    for node in workflow.get("nodes") or []:
        node_id = str(node.get("id") or "")
        if node_id in ids:
            errors.append(f"duplicate node id: {node_id}")
        ids.add(node_id)
        node_type = str(node.get("type") or "")
        if node_type in UNSUPPORTED_IR_TYPES:
            unsupported.append(node_type)
            continue
        if node_type not in NODE_CATALOG:
            unsupported.append(node_type)
            continue
        config = node.get("config") or {}
        for key in NODE_CATALOG[node_type]["required"]:
            value = config.get(key)
            if value is None or value in {"CONFIG_REQUIRED", "GENERATE_REQUIRED"}:
                missing.append(f"{node_id}.{key}")
                warnings.append(f"{node.get('name')}: {key} は未設定です")
        for key in config:
            if any(secret in key.lower() for secret in ["password", "token", "secret", "api_key"]):
                errors.append(f"{node_id}: credentials are not allowed in IR")

    for edge in workflow.get("edges") or []:
        if edge.get("from") not in ids or edge.get("to") not in ids:
            errors.append(f"edge references unknown node: {edge}")
    if not any(node.get("type") == "flow.end" for node in workflow.get("nodes") or []):
        warnings.append("flow.end node is missing")
    return {
        "valid": not errors,
        "errors": errors,
        "warnings": warnings,
        "unsupported_nodes": unsupported,
        "missing_config": missing,
    }
