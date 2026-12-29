#!/bin/sh
# Scheduled live-proof run (Lane 5 item 8, Critic 7,
# 2026-12-07): the env-gated end-to-end proofs that the
# ordinary gate skips on purpose: the live panel run
# against the real judge route and the real-database
# persistence proofs. The ordinary gate cannot run them
# (they need a live judge key and a real SurrealDB), and
# until this job existed nothing ran them on any cadence:
# they skipped silently forever.
#
# Loud by construction:
#   - a missing required env var exits 2 with the names,
#     before any test runs: a misconfigured schedule is a
#     red job, never a green one;
#   - the run itself is judged by
#     scripts/live_proof_check.py, which fails the job
#     unless every named proof appears in the stream with
#     a pass verdict: a proof that skips (its gate env
#     half-set) or never runs fails exactly like a proof
#     that fails.
#
# Required env: CRITIC_LIVE_PANEL=1, MIMO_API_KEY,
# CCW_REALDB_URL, CCW_REALDB_USER, CCW_REALDB_PASS.
# Toolchain resolution follows scripts/check.sh (item 4):
# CRITIC_GO_BIN wins, then a go on PATH, then the known
# install directories.
set -e
cd "$(dirname "$0")/.."

missing=""
[ "${CRITIC_LIVE_PANEL:-}" = "1" ] || missing="$missing CRITIC_LIVE_PANEL"
[ -n "${MIMO_API_KEY:-}" ] || missing="$missing MIMO_API_KEY"
[ -n "${CCW_REALDB_URL:-}" ] || missing="$missing CCW_REALDB_URL"
[ -n "${CCW_REALDB_USER:-}" ] || missing="$missing CCW_REALDB_USER"
[ -n "${CCW_REALDB_PASS:-}" ] || missing="$missing CCW_REALDB_PASS"
if [ -n "$missing" ]; then
  echo "live-proof: required env missing:$missing; refusing to report a proof that cannot run" >&2
  exit 2
fi

if [ -n "${CRITIC_GO_BIN:-}" ]; then
  :
elif command -v go >/dev/null 2>&1; then
  CRITIC_GO_BIN=$(dirname "$(command -v go)")
elif [ -x "$HOME/goroot/go/bin/go" ]; then
  CRITIC_GO_BIN="$HOME/goroot/go/bin"
elif [ -x /usr/local/go/bin/go ]; then
  CRITIC_GO_BIN=/usr/local/go/bin
else
  echo "live-proof: no Go toolchain found; set CRITIC_GO_BIN to its bin directory" >&2
  exit 2
fi
export PATH="$CRITIC_GO_BIN:$PATH"

# Companion branch assembly (Companion Branch Adoption,
# Group 0): the proof tests live on the companion branch
# like every other test, so the proofs run in the same
# assembled tree the gate uses, assembled by the shared
# step (scripts/assemble-gate-tree.sh) rather than a
# second one grown here. The companion checkout is named
# by CRITIC_COMPANION_DIR, defaulting to the sibling
# clone at ~/workspace/critic-lanes/lab when it exists.
# CRITIC_GATE_ASSEMBLED is the recursion stop, shared
# with scripts/check.sh: the assembled run (the scratch
# tree's own copy of this script, whose head cd lands it
# in the scratch) runs in place. The flag is a plain
# environment variable, so the in-place path still
# counts the tree's test files: the flag must never be
# a way to skip both the assembly and the refusal. A
# testless tree, with or without an assembly, refuses
# by name with this script's loud exit code: every named
# proof would vanish from the stream, and naming the
# cause beats the checker's downstream verdict.
if [ -n "${CRITIC_GATE_ASSEMBLED:-}" ]; then
  # In-place path: a genuinely assembled tree carries
  # the tests and passes this count; a testless tree
  # refuses here.
  test_count=$(find . -name '*_test.go' -type f 2>/dev/null | wc -l)
  if [ "$test_count" -eq 0 ]; then
    echo "live-proof: CRITIC_GATE_ASSEMBLED is set but this tree carries no Go test files, so every named proof would vanish from the stream; the flag is a recursion stop for assembled trees, not a way past the refusal; refusing to report a proof that cannot run" >&2
    exit 2
  fi
fi
if [ -z "${CRITIC_GATE_ASSEMBLED:-}" ]; then
  companion_dir=${CRITIC_COMPANION_DIR:-}
  if [ -z "$companion_dir" ] && [ -d "$HOME/workspace/critic-lanes/lab" ]; then
    companion_dir="$HOME/workspace/critic-lanes/lab"
  fi
  if [ -n "$companion_dir" ]; then
    # Beside the repo root, never under the OS temp
    # root, for the same reason scripts/check.sh places
    # its scratch there: the workbench's fetch area is
    # the OS temp root, and a tree under it reads as
    # inside the fetch area.
    proof_scratch=$(mktemp -d "$(dirname "$PWD")/.critic-live-proof.XXXXXX")
    rmdir "$proof_scratch" # worktree add creates the path itself
    if ! sh scripts/assemble-gate-tree.sh "$companion_dir" "$proof_scratch" >/dev/null; then
      echo "live-proof: the companion assembly failed; refusing to report a proof that cannot run" >&2
      sh scripts/assemble-gate-tree.sh --remove "$proof_scratch" 2>/dev/null || true
      exit 2
    fi
    test_count=$(find "$proof_scratch" -name '*_test.go' -type f 2>/dev/null | wc -l)
    if [ "$test_count" -eq 0 ]; then
      echo "live-proof: the assembled tree carries no Go test files, so every named proof would vanish from the stream; refusing to report a proof that cannot run" >&2
      sh scripts/assemble-gate-tree.sh --remove "$proof_scratch" || true
      exit 2
    fi
    export CRITIC_GATE_ASSEMBLED=1
    proof_rc=0
    (cd "$proof_scratch" && sh "$proof_scratch/scripts/live-proof.sh") || proof_rc=$?
    sh scripts/assemble-gate-tree.sh --remove "$proof_scratch" || true
    exit $proof_rc
  fi
  test_count=$(find . -name '*_test.go' -type f 2>/dev/null | wc -l)
  if [ "$test_count" -eq 0 ]; then
    echo "live-proof: this tree carries no Go test files and no companion checkout was found (CRITIC_COMPANION_DIR unset, default sibling clone absent); refusing to report a proof that cannot run" >&2
    exit 2
  fi
fi

stream=$(mktemp)
trap 'rm -f "$stream"' EXIT
# A failing test binary still leaves a full stream; the
# checker below is the verdict, so the go test exit code
# is deliberately not the last word here.
go test -json -count=1 -timeout 30m \
  -run '^(TestLiveBareDomainPanelRun|TestRealDBUploadRoundTripOverLimits|TestRealDBStagedUploadSurvivesRestart|TestRealDBAuthRestartKeepsKeyAndSession|TestRealDBLegacyShapeHydratesCleanIDs|TestRealDBPromotedChunkIdentity)$' \
  ./cmd/workbench/ > "$stream" || true

python3 scripts/live_proof_check.py "$stream" \
  TestLiveBareDomainPanelRun \
  TestRealDBUploadRoundTripOverLimits \
  TestRealDBStagedUploadSurvivesRestart \
  TestRealDBAuthRestartKeepsKeyAndSession \
  TestRealDBLegacyShapeHydratesCleanIDs \
  TestRealDBPromotedChunkIdentity
echo "live-proof: green"
