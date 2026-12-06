"""Unit tests for the analysis worker (stdlib unittest, no external deps)."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import unittest
from pathlib import Path

SRC = Path(__file__).resolve().parents[1] / "src"
sys.path.insert(0, str(SRC))

from worktrace_worker.main import register_handlers  # noqa: E402
from worktrace_worker.mining import build_dfg, normalize_action  # noqa: E402
from worktrace_worker.patterns import sequence_similarity, signature  # noqa: E402
from worktrace_worker.protocol import ProtocolHandler  # noqa: E402
from worktrace_worker.schemas import validate_event  # noqa: E402
from worktrace_worker.scoring import rank_score, score_automation  # noqa: E402
from worktrace_worker.sessions import estimate_sessions  # noqa: E402
from worktrace_worker.workflow import build_workflow_ir, to_triga_yaml, validate_ir  # noqa: E402


def event(event_id: str, timestamp: int, event_type: str, app: str = "Excel", path: str = "") -> dict:
    return {
        "event_id": event_id,
        "schema_version": "1.0",
        "timestamp": timestamp,
        "session_id": "s1",
        "source": "windows",
        "event_type": event_type,
        "actor": {"type": "human", "id": None},
        "application": {"name": app, "process_name": f"{app}.exe"},
        "target": {"type": "file", "path": path} if path else None,
        "attributes": {},
        "privacy": {"classification": "internal", "masked": False},
    }


class ProtocolTests(unittest.TestCase):
    def test_health(self) -> None:
        handler = ProtocolHandler()
        register_handlers(handler)
        response = handler.handle(
            {"protocol_version": "1.0", "request_id": "r1", "method": "worker.health", "params": {}}
        )
        self.assertEqual(response["status"], "success")
        self.assertEqual(response["result"]["status"], "ok")

    def test_unknown_method(self) -> None:
        handler = ProtocolHandler()
        response = handler.handle(
            {"protocol_version": "1.0", "request_id": "r2", "method": "missing", "params": {}}
        )
        self.assertEqual(response["status"], "error")

    def test_jsonl_stdio(self) -> None:
        script = SRC / "worktrace_worker" / "main.py"
        payload = json.dumps(
            {"protocol_version": "1.0", "request_id": "r3", "method": "worker.health", "params": {}}
        ) + "\n"
        result = subprocess.run(
            [sys.executable, str(script)],
            input=payload,
            capture_output=True,
            text=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        response = json.loads(result.stdout.strip().splitlines()[-1])
        self.assertEqual(response["request_id"], "r3")

    def test_japanese_response_is_utf8(self) -> None:
        # Regression: on Japanese Windows Python may default to cp932. The
        # worker must still emit strict UTF-8 because Rust reads lines as UTF-8.
        script = SRC / "worktrace_worker" / "main.py"
        env = dict(os.environ)
        env["PYTHONIOENCODING"] = "cp932"
        env.pop("PYTHONUTF8", None)
        request = {
            "protocol_version": "1.0",
            "request_id": "r-utf8",
            "method": "analyze.automation",
            "params": {
                "process_model": {
                    "name": "売上報告書",
                    "confidence": 0.9,
                    "frequency_count": 20,
                    "average_duration_ms": 600000,
                    "steps": [{"action": "python.script"}],
                    "variants": [{"frequency_count": 18}],
                }
            },
        }
        result = subprocess.run(
            [sys.executable, str(script)],
            input=json.dumps(request, ensure_ascii=False).encode("utf-8"),
            capture_output=True,
            env=env,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode("utf-8", "replace"))
        text = result.stdout.decode("utf-8")  # strict: must not raise
        response = json.loads(text.strip().splitlines()[-1])
        self.assertEqual(response["status"], "success")
        self.assertIn("フォルダ", response["result"]["recommendation"]["missing_information"][0])


class SessionTests(unittest.TestCase):
    def test_splits_on_idle_gap(self) -> None:
        events = [
            event("e1", 0, "file.created"),
            event("e2", 10_000, "file.modified"),
            event("e3", 60 * 60 * 1000, "file.created"),
        ]
        sessions = estimate_sessions(events, gap_ms=10 * 60 * 1000)
        self.assertEqual(len(sessions), 2)
        self.assertTrue(sessions[1]["long_break_before"])


class MiningTests(unittest.TestCase):
    def test_normalize_and_dfg(self) -> None:
        self.assertEqual(normalize_action(event("e", 0, "file.created")), "file.create")
        dfg = build_dfg(
            [[{"action": "a", "timestamp": 0}, {"action": "b", "timestamp": 1000}]]
        )
        self.assertEqual(dfg["edges"][0]["count"], 1)
        self.assertEqual(dfg["edges"][0]["avg_duration_ms"], 1000)

    def test_signature_ignores_volatile_fields(self) -> None:
        left = [{"action": "file.create", "timestamp": 1, "path": "a.xlsx"}]
        right = [{"action": "file.create", "timestamp": 999, "path": "b.xlsx"}]
        self.assertEqual(signature(left), signature(right))
        self.assertEqual(sequence_similarity(["a", "b"], ["a", "b"]), 1.0)


class AutomationTests(unittest.TestCase):
    def test_score_and_rank(self) -> None:
        result = score_automation(
            {
                "frequency_count": 20,
                "confidence": 0.9,
                "steps": [{"action": "python.script"}],
                "variants": [{"frequency_count": 18}],
            }
        )
        self.assertGreater(result["score"], 0)
        self.assertEqual(result["rank"], rank_score(result["score"]))
        self.assertTrue(result["recommendation"]["human_review_required"])


class WorkflowTests(unittest.TestCase):
    def test_ir_and_yaml(self) -> None:
        ir = build_workflow_ir(
            {
                "id": "proc_1",
                "name": "テスト業務",
                "steps": [
                    {"action": "file.create", "description": "ファイルを作成"},
                    {"action": "python.script", "description": "集計"},
                ],
            }
        )
        report = validate_ir(ir)
        self.assertTrue(report["valid"])
        self.assertTrue(report["missing_config"])
        yaml_text, triga_report = to_triga_yaml(ir)
        self.assertIn("schema_version: 1", yaml_text)
        self.assertIn("type: file.list", yaml_text)
        self.assertIn("source_port: next", yaml_text)
        self.assertIsNotNone(triga_report["legacy_automation"])


class SchemaTests(unittest.TestCase):
    def test_event_validation(self) -> None:
        self.assertEqual(validate_event(event("e", 0, "file.created")), [])
        broken = event("e", 0, "file.created")
        broken["schema_version"] = "2.0"
        self.assertTrue(validate_event(broken))


if __name__ == "__main__":
    unittest.main()
