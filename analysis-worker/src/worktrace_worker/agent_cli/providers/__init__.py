"""Provider-specific adapters. No credentials are stored or replicated here."""

DEFAULTS = {
    "nami": {
        "program": "nami",
        "args": ["{prompt}", "--no-session"],
        "input_mode": "stdin",
        "output_mode": "stdout_json",
    },
    "hermes": {
        "program": "hermes",
        "args": ["run", "--non-interactive", "{prompt}"],
        "input_mode": "stdin",
        "output_mode": "stdout_json",
    },
}


def defaults_for(provider_id: str) -> dict:
    return dict(DEFAULTS.get(provider_id, {}))
