"""Builds argv for non-interactive CLI invocation without shell string execution."""

from __future__ import annotations

from pathlib import Path
from typing import Any


def build_command(
    provider: dict[str, Any],
    request: dict[str, Any],
    input_path: Path,
    output_path: Path,
    work_dir: Path,
) -> tuple[str, list[str], dict[str, str]]:
    program = str(provider.get("program") or "")
    if not program:
        raise ValueError("provider program is required")
    replacements = {
        "{prompt}": request_to_prompt(request),
        "{input_file}": str(input_path),
        "{output_file}": str(output_path),
        "{workspace}": str(work_dir),
        "{request_id}": str(request.get("request_id") or ""),
    }
    args = [str(provider_arg) for provider_arg in provider.get("args") or []]
    args = [replace(arg, replacements) for arg in args]
    mode = provider.get("input_mode", "stdin")
    if mode == "file_argument":
        args.append(str(provider.get("input_argument") or "--input"))
        args.append(str(input_path))
    elif mode == "temp_file":
        args.append(str(input_path))
    elif mode != "stdin":
        raise ValueError(f"unsupported input_mode: {mode}")

    environment = {}
    for name in provider.get("environment_allowlist") or []:
        import os

        if name in os.environ:
            environment[name] = os.environ[name]
    return program, args, environment


def replace(text: str, replacements: dict[str, str]) -> str:
    for key, value in replacements.items():
        text = text.replace(key, value)
    return text


def request_to_prompt(request: dict[str, Any]) -> str:
    """CLI agents accept a prompt; embed the structured context as JSON text."""
    import json

    return json.dumps(request, ensure_ascii=False)
