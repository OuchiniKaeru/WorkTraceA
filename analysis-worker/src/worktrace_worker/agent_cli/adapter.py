"""External AI Agent CLI runner (spec 10.4).

Rust Core normally owns process execution; this adapter is provided for worker-side
analysis scripts and tests. It never reads or stores agent credentials.
"""

from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from .command_builder import build_command
from .protocol import validate_response
from .response_parser import extract_json


class AgentCliAdapter:
    def __init__(self, timeout_seconds: int = 600, retry_count: int = 1):
        self.timeout_seconds = timeout_seconds
        self.retry_count = retry_count

    def run(self, provider: dict[str, Any], request: dict[str, Any]) -> dict[str, Any]:
        errors: list[str] = []
        for attempt in range(self.retry_count + 1):
            try:
                with tempfile.TemporaryDirectory(prefix="worktrace-ai-") as tmp:
                    work_dir = Path(tmp)
                    input_path = work_dir / "input.json"
                    output_path = work_dir / "output.json"
                    input_path.write_text(
                        json.dumps(request, ensure_ascii=False), encoding="utf-8"
                    )
                    program, args, environment = build_command(
                        provider, request, input_path, output_path, work_dir
                    )
                    process = subprocess.Popen(
                        [program, *args],
                        stdin=subprocess.PIPE if provider.get("input_mode", "stdin") == "stdin" else subprocess.DEVNULL,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                        text=True,
                        encoding="utf-8",
                        cwd=str(work_dir),
                        env=environment,
                    )
                    if provider.get("input_mode", "stdin") == "stdin":
                        assert process.stdin is not None
                        process.stdin.write(json.dumps(request, ensure_ascii=False) + "\n")
                        process.stdin.close()
                    stdout, stderr = process.communicate(timeout=self.timeout_seconds)
                    if process.returncode != 0:
                        raise RuntimeError(
                            f"{program} exited {process.returncode}: {stderr[:500]}"
                        )
                    text = (
                        output_path.read_text(encoding="utf-8")
                        if provider.get("output_mode") == "json_file"
                        else stdout
                    )
                    if len(text) > 1024 * 1024:
                        raise RuntimeError("AI output exceeds size limit")
                    response = extract_json(text)
                    return validate_response(
                        response, request, str(request.get("task_id") or "")
                    )
            except Exception as exc:  # noqa: BLE001
                errors.append(str(exc))
        raise RuntimeError(f"AI agent failed after {self.retry_count + 1} attempts: {errors[-1]}")
