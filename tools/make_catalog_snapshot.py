#!/usr/bin/env python3
"""Build the bundled models.dev catalog snapshot.

Reads a models.dev feed (a local JSON file path given as the
first argument, or the live feed downloaded from the
catalog_url setting when no argument is given) and writes
core/16-cloud-brain/assets/catalog-snapshot.json holding
only the providers the bundled snapshot covers, each model
trimmed to the fields the catalog parser reads: id, name,
reasoning, tool_call, modalities.input, limit, and cost
input/output. The snapshot is the cloud brain's fallback
catalog before the first feed refresh; its date is the
catalog_snapshot_date setting in core/01-config.
"""

import json
import sys
import urllib.request
from pathlib import Path

FEED_URL = "https://models.dev/api.json"
PROVIDERS = ("kilo", "openrouter")
REPO_ROOT = Path(__file__).resolve().parent.parent
OUT_PATH = REPO_ROOT / "core" / "16-cloud-brain" / "assets" / "catalog-snapshot.json"


def load_feed(argv):
    if len(argv) > 1:
        return json.loads(Path(argv[1]).read_text(encoding="utf-8"))
    with urllib.request.urlopen(FEED_URL, timeout=30) as response:
        return json.loads(response.read().decode("utf-8"))


def trim_model(model):
    trimmed = {}
    for key in ("id", "name", "reasoning", "tool_call"):
        if key in model:
            trimmed[key] = model[key]
    modalities = model.get("modalities") or {}
    if "input" in modalities:
        trimmed["modalities"] = {"input": modalities["input"]}
    if "limit" in model:
        trimmed["limit"] = model["limit"]
    cost = model.get("cost") or {}
    trimmed_cost = {k: cost[k] for k in ("input", "output") if k in cost}
    if trimmed_cost:
        trimmed["cost"] = trimmed_cost
    return trimmed


def main():
    feed = load_feed(sys.argv)
    snapshot = {}
    model_count = 0
    for provider_id in PROVIDERS:
        provider = feed.get(provider_id)
        if provider is None:
            print(f"warning: provider {provider_id} missing from feed", file=sys.stderr)
            continue
        models = {
            model_id: trim_model(model)
            for model_id, model in sorted(provider.get("models", {}).items())
        }
        model_count += len(models)
        snapshot[provider_id] = {
            "id": provider.get("id", provider_id),
            "name": provider.get("name", provider_id),
            "models": models,
        }
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(
        json.dumps(snapshot, indent=1, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT_PATH} ({OUT_PATH.stat().st_size} bytes, {model_count} models)")


if __name__ == "__main__":
    main()
