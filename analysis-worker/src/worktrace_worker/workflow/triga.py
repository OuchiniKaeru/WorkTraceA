"""Workflow IR -> TrigA YAML (schema_version 1, verified node catalog)."""

from __future__ import annotations

from typing import Any

try:
    import yaml
except ImportError:  # pragma: no cover - stdlib-only fallback emitter
    yaml = None

from .catalog import NODE_CATALOG
from .ir import validate_ir


def to_triga_yaml(ir: dict[str, Any]) -> tuple[str, dict[str, Any]]:
    report = validate_ir(ir)
    workflow = ir["workflow"]
    nodes = []
    for index, node in enumerate(workflow.get("nodes") or []):
        node_type = node["type"]
        if node_type not in NODE_CATALOG:
            raise ValueError(f"unsupported node type: {node_type}")
        nodes.append(
            {
                "id": node["id"],
                "type": node_type,
                "position": {
                    "x": 80 + (index % 4) * 240,
                    "y": 120 + (index // 4) * 160,
                },
                "config": sanitize(node.get("config") or {}),
            }
        )
    edges = [
        {
            "id": f"e{index + 1}",
            "source": edge["from"],
            "source_port": edge.get("source_port", "next"),
            "target": edge["to"],
            "target_port": edge.get("target_port", "in"),
        }
        for index, edge in enumerate(workflow.get("edges") or [])
    ]
    trigger = workflow.get("trigger") or {}
    triggers = (
        [
            {
                "type": "schedule",
                "schedule": trigger.get("schedule"),
                "timezone": trigger.get("timezone"),
                "enabled": True,
            }
        ]
        if trigger.get("type") == "schedule"
        else []
    )
    document = {
        "schema_version": 1,
        "workflow": {
            "id": workflow["id"],
            "name": workflow["name"],
            "description": workflow.get("description", ""),
            "enabled": False,
        },
        "settings": {
            "default_timeout_seconds": 300,
            "default_max_attempts": 1,
            "retry_delay_seconds": 1,
            "retry_backoff": "fixed",
            "max_retry_delay_seconds": 10,
            "failure_policy": "stop",
        },
        "triggers": triggers,
        "inputs": {},
        "nodes": nodes,
        "edges": edges,
    }
    if yaml is not None:
        text = yaml.safe_dump(document, allow_unicode=True, sort_keys=False)
    else:  # minimal deterministic emitter
        import json

        text = json.dumps(document, ensure_ascii=False, indent=2)
    report["legacy_automation"] = {
        "trigger": (
            {
                "type": "scheduled",
                "schedule": trigger.get("schedule"),
                "timezone": trigger.get("timezone"),
            }
            if trigger.get("type") == "schedule"
            else {"type": "manual"}
        ),
        "workflow_id": workflow["id"],
        "note": "TrigA v0.2 workflow YAML triggers block is inert; link via /api/workflows/{id}/triggers.",
    }
    return text, report


def sanitize(config: dict[str, Any]) -> dict[str, Any]:
    secrets = {"password", "token", "secret", "api_key", "credential"}
    return {key: value for key, value in config.items() if key.lower() not in secrets}
