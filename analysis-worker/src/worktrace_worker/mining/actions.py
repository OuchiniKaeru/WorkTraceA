"""Normalizes OS/application specific events to stable action categories (spec 9.2)."""

from __future__ import annotations

from typing import Any

# Event type -> common action. Versioned rules allow reproducible re-analysis.
RULES_VERSION = "1.0"

EVENT_ACTION_RULES: dict[str, str] = {
    "app.started": "app.open",
    "app.activated": "app.use",
    "app.stopped": "app.close",
    "window.activated": "window.focus",
    "file.created": "file.create",
    "file.modified": "file.edit",
    "file.deleted": "file.delete",
    "file.renamed": "file.rename",
    "file.moved": "file.move",
    "browser.navigation": "web.navigate",
    "browser.download": "web.download",
    "office.workbook.opened": "office.open",
    "office.workbook.saved": "office.save",
    "office.sheet.changed": "office.edit",
    "clipboard.copy_detected": "clipboard.copy",
    "screen.snapshot_created": "screen.snapshot",
    "agent.tool.started": "agent.tool_start",
    "agent.tool.completed": "agent.tool_end",
    "agent.task.completed": "agent.task_end",
}

APPLICATION_HINTS: dict[str, str] = {
    "excel": "spreadsheet",
    "word": "document",
    "outlook": "email.app_use",
    "chrome": "browser",
    "edge": "browser",
    "firefox": "browser",
    "python": "command.execute",
    "powershell": "command.execute",
    "cmd": "command.execute",
    "terminal": "command.execute",
}


def normalize_action(event: dict[str, Any]) -> str:
    event_type = str(event.get("event_type") or "")
    application = str((event.get("application") or {}).get("name") or "").lower()
    process = str((event.get("application") or {}).get("process_name") or "").lower()
    target_type = str((event.get("target") or {}).get("type") or "").lower()

    if event_type in EVENT_ACTION_RULES:
        action = EVENT_ACTION_RULES[event_type]
        if action == "app.use" and target_type == "window":
            return "app.use"
        return action
    for name, action in APPLICATION_HINTS.items():
        if name in application or name in process:
            return action
    if target_type in {"file", "url", "window"}:
        return f"{target_type}.use"
    return "unknown"


def action_label(action: str, application: str = "") -> str:
    labels = {
        "app.open": "アプリケーションを開く",
        "app.use": "アプリケーションを操作する",
        "file.create": "ファイルを作成する",
        "file.edit": "ファイルを編集する",
        "file.move": "ファイルを移動する",
        "file.rename": "ファイル名を変更する",
        "file.delete": "ファイルを削除する",
        "web.navigate": "Webページを開く",
        "web.input": "Webシステムへ入力する",
        "email.app_use": "メールアプリを操作する",
        "command.execute": "コマンドを実行する",
        "data.prepare": "データを準備する",
        "notification.log": "完了を記録する",
    }
    base = labels.get(action, action)
    return f"{application}: {base}" if application else base
