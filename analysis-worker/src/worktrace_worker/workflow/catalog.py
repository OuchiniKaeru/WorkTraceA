"""Verifiable TrigA v0.2 node catalog (TrigA-Rust node_registry.rs)."""

NODE_CATALOG: dict[str, dict] = {
    "trigger.manual": {"required": []},
    "trigger.input": {"required": []},
    "flow.end": {"required": []},
    "command.exec": {"required": ["program"]},
    "python.script": {"required": ["script"]},
    "shell.exec": {"required": ["command"]},
    "file.list": {"required": ["path"]},
    "file.copy": {"required": ["source", "destination"]},
    "file.move": {"required": ["source", "destination"]},
    "logic.condition": {"required": []},
    "logic.switch": {"required": ["value", "cases"]},
    "notification.log": {"required": []},
    "http.request": {"required": ["url"]},
    "data.transform": {"required": []},
    "flow.delay": {"required": []},
    "file.wait_ready": {"required": ["path"]},
    "notify.desktop": {"required": ["message"]},
    "trigger.url_changed": {"required": ["url"]},
    "flow.for_each": {"required": ["items"]},
    "flow.parallel": {"required": []},
}

UNSUPPORTED_IR_TYPES = {"browser.navigate", "office.excel", "email.send"}
