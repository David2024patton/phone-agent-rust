#!/usr/bin/env python3
"""Per-package skip report for the gate (Lane 5 item 10,
Critic 7, 2026-12-07).

Reads a `go test -json ./...` event stream (the file named
on the command line) and prints every skipped test grouped
by package. A skip the allowlist does not name fails the
gate: scripts/check-skip-allowlist.txt carries one line per
allowed skip, "package test-name reason...", and the reason
is part of the record, so an allowed skip is a decision a
reader can audit, not a habit.

A skip is a test that did not run. In core packages a silent
skip is how a gate goes green while proving nothing, which
is the defect this report exists to catch; the bridge,
parity, and torchd entries on the allowlist are the known
family (they skip when the engine wasm is not built into
the tree), each named with its gate.

Exit status: 0 when every skip is allowlisted, 1 when any
skip is not, 2 when the stream cannot be read.
"""

import json
import sys
from pathlib import Path

ALLOWLIST = Path(__file__).with_name("check-skip-allowlist.txt")


def load_allowlist():
    allowed = {}
    if not ALLOWLIST.exists():
        return allowed
    for line in ALLOWLIST.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 2)
        if len(parts) < 2:
            continue
        allowed[(parts[0], parts[1])] = parts[2] if len(parts) > 2 else ""
    return allowed


def main():
    if len(sys.argv) != 2:
        print("usage: check_skip_report.py <go-test-json-file>", file=sys.stderr)
        return 2
    allowed = load_allowlist()
    skips = {}
    try:
        stream = Path(sys.argv[1]).read_text(errors="ignore").splitlines()
    except OSError as e:
        print(f"skip report: cannot read the test stream: {e}", file=sys.stderr)
        return 2
    for line in stream:
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if ev.get("Action") != "skip" or not ev.get("Test"):
            continue
        # Only whole-test skips count; a skipped subtest
        # rides under its parent test's own verdict.
        if "/" in ev["Test"]:
            continue
        skips.setdefault(ev.get("Package", ""), []).append(ev["Test"])

    unlisted = []
    total = 0
    print("== skip report (per package) ==")
    for pkg in sorted(skips):
        names = sorted(set(skips[pkg]))
        total += len(names)
        print(f"{pkg}: {len(names)} skipped")
        for name in names:
            reason = allowed.get((pkg, name))
            if reason is None:
                unlisted.append((pkg, name))
                print(f"  UNLISTED SKIP: {name}")
            else:
                print(f"  allowed: {name} ({reason})")
    if total == 0:
        print("no test skips recorded")
    if unlisted:
        print(
            "skip report: unlisted skips fail the gate; "
            "either fix the skip or name it in scripts/check-skip-allowlist.txt with its reason:",
            file=sys.stderr,
        )
        for pkg, name in unlisted:
            print(f"  {pkg} {name}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
