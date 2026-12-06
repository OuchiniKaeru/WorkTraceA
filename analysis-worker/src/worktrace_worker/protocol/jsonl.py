"""JSON Lines stdio protocol. Only JSON responses may be written to stdout."""

from __future__ import annotations

import json
import sys
from typing import Any, Callable, Iterable, Iterator

PROTOCOL_VERSION = "1.0"

Handler = Callable[[str, dict[str, Any]], Any]


def configure_stdio() -> None:
    """Force UTF-8 stdin/stdout. Rust speaks UTF-8 JSONL regardless of the OS locale.

    On Japanese Windows, Python defaults to cp932; without this, Japanese text in
    responses is encoded as cp932 and the Rust reader rejects it as invalid UTF-8.
    """
    for stream in (sys.stdin, sys.stdout):
        reconfigure = getattr(stream, "reconfigure", None)
        if callable(reconfigure):
            try:
                reconfigure(encoding="utf-8", errors="strict")
            except (OSError, ValueError):
                pass


def read_requests(stream: Any = None) -> Iterator[dict[str, Any]]:
    if stream is None:
        configure_stdio()
    stream = stream if stream is not None else sys.stdin
    for line in stream:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except json.JSONDecodeError as exc:
            yield {"_invalid": True, "error": f"invalid JSON: {exc}"}
            continue
        yield request


def write_response(response: dict[str, Any], stream: Any = None) -> None:
    stream = stream if stream is not None else sys.stdout
    stream.write(json.dumps(response, ensure_ascii=False, separators=(",", ":")) + "\n")
    stream.flush()


class ProtocolHandler:
    def __init__(self) -> None:
        self._handlers: dict[str, Handler] = {}
        self.shutdown_requested = False

    def register(self, method: str, handler: Handler) -> None:
        self._handlers[method] = handler

    def handle(self, request: dict[str, Any]) -> dict[str, Any]:
        if request.get("_invalid"):
            return {
                "protocol_version": PROTOCOL_VERSION,
                "request_id": None,
                "status": "error",
                "result": None,
                "error": request.get("error", "invalid request"),
            }
        request_id = request.get("request_id")
        method = request.get("method", "")
        version = request.get("protocol_version")
        if version != PROTOCOL_VERSION:
            return self._error(request_id, f"unsupported protocol_version: {version}")
        handler = self._handlers.get(method)
        if handler is None:
            return self._error(request_id, f"unknown method: {method}")
        try:
            result = handler(request_id, request.get("params") or {})
            return {
                "protocol_version": PROTOCOL_VERSION,
                "request_id": request_id,
                "status": "success",
                "result": result,
                "error": None,
            }
        except Exception as exc:  # noqa: BLE001 - errors must be returned, never crash the worker
            print(f"worker handler {method} failed: {exc}", file=sys.stderr)
            return self._error(request_id, str(exc))

    @staticmethod
    def _error(request_id: Any, message: str) -> dict[str, Any]:
        return {
            "protocol_version": PROTOCOL_VERSION,
            "request_id": request_id,
            "status": "error",
            "result": None,
            "error": message,
        }

    def serve(self, requests: Iterable[dict[str, Any]] | None = None) -> None:
        if requests is None:
            configure_stdio()
        for request in requests if requests is not None else read_requests():
            response = self.handle(request)
            write_response(response)
            if self.shutdown_requested:
                break
