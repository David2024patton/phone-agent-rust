#!/usr/bin/env python3
"""Verdict for the scheduled live-proof run (Lane 5 item 8,
Critic 7, 2026-12-07).

Reads a `go test -json` event stream (the file named on the
command line) and the list of test names that MUST have run
and passed (the remaining arguments). The live proofs are
env-gated by design: without their env they skip, and a
scheduled job whose proofs all skipped is a green run that
proved nothing, the exact failure this checker exists to
catch. Every named test must appear in the stream with a
pass verdict; a skip, a fail, or a test that never appears
at all fails the job, naming the test.

Exit status: 0 when every named test passed, 1 otherwise,
2 when the stream cannot be read.
"""

import json
import sys
from pathlib import Path


def main():
    if len(sys.argv) < 3:
        print("usage: live_proof_check.py <go-test-json-file> <test> [test...]", file=sys.stderr)
        return 2
    try:
        stream = Path(sys.argv[1]).read_text(errors="ignore").splitlines()
    except OSError as e:
        print(f"live proof: cannot read the test stream: {e}", file=sys.stderr)
        return 2
    verdicts = {}
    for line in stream:
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        action = ev.get("Action")
        test = ev.get("Test") or ""
        if action in ("pass", "fail", "skip") and test and "/" not in test:
            verdicts[test] = action
    bad = []
    for name in sys.argv[2:]:
        verdict = verdicts.get(name)
        if verdict != "pass":
            bad.append(f"{name}: {verdict or 'never ran'}")
    if bad:
        print("live proof FAILED: these proofs did not pass:", file=sys.stderr)
        for entry in bad:
            print(f"  {entry}", file=sys.stderr)
        return 1
    print(f"live proof: all {len(sys.argv) - 2} named proofs passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
