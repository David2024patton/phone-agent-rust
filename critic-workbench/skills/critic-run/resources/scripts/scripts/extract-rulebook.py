#!/usr/bin/env python3
"""Extract the Critic rulebook bundle from a full-text repo copy.

Lane T-E.1 (PLAN S13): the workbench panel judges with the Critic
rulebook in reach, so the bundle ships inside the binary as data.
The source of truth is a full-text copy of David2024patton/
custom-skills (personas/critic plus personas/skeptic), flattened
into one text file with sections of the form:

    ===== FILE: <path> =====
    <verbatim content>
    ===== END FILE: <path> =====

This script pulls the panel-facing pieces out of that flatten and
writes them, byte for byte, into internal/rulebook/bundle/:

    bundle/manifest.json            personas/critic/critic.manifest.json
    bundle/soul.md                  personas/critic/SOUL.md
    bundle/checklists/<lens>.json   personas/critic/checklists/<lens>.checklist.json
    bundle/references/<relpath>     personas/critic/references/<relpath>
    bundle/calibration/<relpath>    personas/critic/calibration/<relpath>
    bundle/bundle.json              stamp generated here

The stamp records the source repo, the source HEAD, the manifest
registryHash, and the payload file count, so a report can name the
exact rulebook it was judged against. Bundle updates arrive as new
repo copies and replace the bundle whole by re-running this
script; nothing in the bundle is hand edited.

The script refuses loudly when the source does not match the
measured inventory (manifest counts, per-lens item counts, unique
item ids): a bundle swap that changes shape must be a deliberate
act, never a silent drift.

Usage:
    python3 scripts/extract-rulebook.py [flatten-file] [bundle-dir]

Defaults: the 2026-10-30 copy under ~/workspace/user/files/ and
internal/rulebook/bundle/ relative to the repo root (this script's
parent directory).
"""

import json
import re
import sys
from pathlib import Path

SOURCE_REPO = "David2024patton/custom-skills"
SOURCE_HEAD = "666a4ee4824cdd20876e51756aa96420e2c6bfb0"
LENSES = ["claims", "code", "compliance", "growth", "ux"]

# Measured inventory of the 2026-11-03 copy (Wave 1: inference-engine
# specialization, CODE-INF/CLAIMS-INF items, model registries, manifest
# probes 24 -> 27, references 20 -> 22). A re-extraction from a newer
# copy updates these numbers deliberately, in the same commit as the
# new bundle.
EXPECTED = {
    "manifest_schema": 1,
    "stacks": 13,
    "tools": 27,
    "gates": 55,
    "items": {"claims": 34, "code": 149, "compliance": 53, "growth": 31, "ux": 44},
    "references": 22,
    "calibration": 5,
}

FILE_MARK = re.compile(r"^===== FILE: (.+?) =====$", re.M)
END_MARK = "===== END FILE: {} ====="


def fail(msg):
    print(f"extract-rulebook: REFUSED: {msg}", file=sys.stderr)
    sys.exit(1)


def parse_flatten(text):
    """Split the flatten into {path: content}, markers excluded.

    Content is the exact byte range between the FILE marker line
    and the END marker line, so a file that ends in a newline keeps
    it and nothing is re-wrapped or re-encoded.
    """
    files = {}
    for m in FILE_MARK.finditer(text):
        path = m.group(1)
        end = END_MARK.format(path)
        j = text.find(end, m.end())
        if j < 0:
            fail(f"no END marker for {path}")
        body = text[m.end():j]
        if body.startswith("\n"):
            body = body[1:]
        if path in files:
            fail(f"duplicate section for {path}")
        files[path] = body
    return files


def main():
    repo_root = Path(__file__).resolve().parent.parent
    src = Path(sys.argv[1]) if len(sys.argv) > 1 else (
        Path.home() / "workspace/user/files/Critic_repo_full_text_copy_2026-10-30.txt")
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else (
        repo_root / "internal/rulebook/bundle")
    if not src.is_file():
        fail(f"source flatten not found: {src}")

    files = parse_flatten(src.read_text(encoding="utf-8"))

    def need(path):
        if path not in files:
            fail(f"section missing from flatten: {path}")
        return files[path]

    manifest_raw = need("personas/critic/critic.manifest.json")
    manifest = json.loads(manifest_raw)
    if manifest.get("schemaVersion") != EXPECTED["manifest_schema"]:
        fail(f"manifest schemaVersion {manifest.get('schemaVersion')!r}, "
             f"want {EXPECTED['manifest_schema']}")
    for key, want in (("stacks", EXPECTED["stacks"]),
                      ("tools", EXPECTED["tools"]),
                      ("gates", EXPECTED["gates"])):
        if len(manifest.get(key, [])) != want:
            fail(f"manifest {key} count {len(manifest.get(key, []))}, want {want}")
    registry_hash = manifest.get("registryHash", "")
    if not registry_hash:
        fail("manifest carries no registryHash")

    checklists = {}
    seen_ids = set()
    for lens in LENSES:
        raw_cl = need(f"personas/critic/checklists/{lens}.checklist.json")
        cl = json.loads(raw_cl)
        if cl.get("lens") != lens:
            fail(f"checklist for {lens} declares lens {cl.get('lens')!r}")
        items = cl.get("items", [])
        if len(items) != EXPECTED["items"][lens]:
            fail(f"checklist {lens} has {len(items)} items, "
                 f"want {EXPECTED['items'][lens]}")
        for it in items:
            if it["id"] in seen_ids:
                fail(f"duplicate checklist item id: {it['id']}")
            seen_ids.add(it["id"])
            if not str(it.get("passCriteria", "")).strip() \
                    or not str(it.get("failCriteria", "")).strip():
                fail(f"item {it['id']} has empty pass or fail criteria")
        checklists[lens] = raw_cl

    references = {}
    prefix = "personas/critic/references/"
    for path in sorted(files):
        if path.startswith(prefix):
            references[path[len(prefix):]] = files[path]
    if len(references) != EXPECTED["references"]:
        fail(f"found {len(references)} reference files, "
             f"want {EXPECTED['references']}")

    calibration = {}
    cal_prefix = "personas/critic/calibration/"
    for path in sorted(files):
        if path.startswith(cal_prefix):
            calibration[path[len(cal_prefix):]] = files[path]
    if len(calibration) != EXPECTED["calibration"]:
        fail(f"found {len(calibration)} calibration files, "
             f"want {EXPECTED['calibration']}")

    soul = need("personas/critic/SOUL.md")

    # Payload first, stamp last: the stamp counts the payload.
    payload = {"manifest.json": manifest_raw, "soul.md": soul}
    for lens in LENSES:
        payload[f"checklists/{lens}.json"] = checklists[lens]
    for rel, body in references.items():
        payload[f"references/{rel}"] = body
    for rel, body in calibration.items():
        payload[f"calibration/{rel}"] = body

    stamp = {
        "format_version": 1,
        "source_repo": SOURCE_REPO,
        "source_head": SOURCE_HEAD,
        "registry_hash": registry_hash,
        "extracted_from": src.name,
        "file_count": len(payload),
    }

    for rel, body in sorted(payload.items()):
        dest = out / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(body, encoding="utf-8")
    (out / "bundle.json").write_text(
        json.dumps(stamp, indent=2) + "\n", encoding="utf-8")

    print(f"extract-rulebook: wrote {len(payload)} payload files plus "
          f"bundle.json to {out}")
    print(f"  registry_hash {registry_hash}")
    print(f"  items {sum(EXPECTED['items'].values())} across "
          f"{len(LENSES)} lenses, references {len(references)}, "
          f"calibration {len(calibration)}")


if __name__ == "__main__":
    main()
