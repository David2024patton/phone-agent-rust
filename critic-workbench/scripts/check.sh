#!/bin/sh
# Critic Workbench gate: format, vet, tests, house scans. Nothing lands on red.
set -e
# Companion branch assembly (Companion Branch Adoption,
# Group 0): the repo's tests and fixtures live on the
# standing companion branch (the lab branch), so the
# gate runs against an assembled tree: this checkout at
# its head, with the companion checkout's files copied
# over it (scripts/assemble-gate-tree.sh). The overlay
# never commits, so the assembled tree's HEAD is this
# checkout's HEAD, and every step below runs unchanged
# inside it. The companion checkout is named by
# CRITIC_COMPANION_DIR, defaulting to the sibling clone
# at ~/workspace/critic-lanes/lab when it exists.
#
# The loud refusal: a tree carrying no Go tests is a
# gate that proves nothing while printing green (go test
# over a testless module exits 0 package by package), so
# the gate counts the assembled tree's test files and
# refuses a testless one by name instead of printing
# ALL GATES GREEN. That silent green is the failure this
# step exists to prevent.
#
# CRITIC_GATE_ASSEMBLED is the recursion stop: the
# assembled run itself, and any gate re-entered from
# inside it (the runner's evidence step runs this script
# in a clone of the assembled tree), run in place. The
# flag is a plain environment variable, though, so the
# in-place path still counts the tree's test files and
# refuses a testless one by name: the flag must never be
# a way to skip both the assembly and the refusal and
# let the body print ALL GATES GREEN over a tree that
# tests nothing.
count_go_tests() { find "$1" -name '*_test.go' -type f 2>/dev/null | wc -l; }
if [ -n "${CRITIC_GATE_ASSEMBLED:-}" ]; then
  # In-place path: a genuinely assembled tree, and the
  # runner's re-entered clone of one, carry the tests
  # and pass this count; a testless tree refuses here.
  test_count=$(count_go_tests .)
  if [ "$test_count" -eq 0 ]; then
    echo "check.sh: gate refusal (testless tree, CRITIC_GATE_ASSEMBLED set): this tree carries no Go test files, so this gate would test nothing; CRITIC_GATE_ASSEMBLED is the assembled run's recursion stop, not a way past the refusal; refusing to print ALL GATES GREEN." >&2
    exit 1
  fi
fi
if [ -z "${CRITIC_GATE_ASSEMBLED:-}" ]; then
  gate_src=$(cd "$(dirname "$0")/.." && pwd)
  companion_dir=${CRITIC_COMPANION_DIR:-}
  if [ -z "$companion_dir" ] && [ -d "$HOME/workspace/critic-lanes/lab" ]; then
    companion_dir="$HOME/workspace/critic-lanes/lab"
  fi
  if [ -n "$companion_dir" ]; then
    # Mint the gate run ID here, ahead of the body's own
    # minting below, so the pairing line can sit beside
    # it; an ID handed in by the caller still wins.
    if [ -z "${CRITIC_GATE_RUN_ID:-}" ]; then
      gate_head=$(git -C "$gate_src" rev-parse --short HEAD 2>/dev/null || echo nogit)
      CRITIC_GATE_RUN_ID="gate-$(date -u +%Y%m%dT%H%M%SZ)-$gate_head"
      export CRITIC_GATE_RUN_ID
    fi
    # The scratch tree sits beside the source checkout,
    # never under the OS temp root: the workbench's fetch
    # area IS the OS temp root, and a tree under it reads
    # as inside the fetch area (a packbuild gate test
    # states that setup assumption in so many words), so
    # a scratch minted by a bare mktemp under TMPDIR
    # breaks the gate it is meant to serve.
    gate_scratch=$(mktemp -d "$(dirname "$gate_src")/.critic-gate-assembly.XXXXXX")
    rmdir "$gate_scratch" # worktree add creates the path itself
    # A mid-assembly failure must fail closed AND clean
    # up: a bare command substitution under set -e would
    # abort the script here and leak the half-built
    # scratch tree and its worktree registration. So the
    # status is captured (the shape scripts/live-proof.sh
    # already uses), and a failure removes the scratch
    # before the named refusal exits.
    if ! assembly_out=$(sh "$gate_src/scripts/assemble-gate-tree.sh" "$companion_dir" "$gate_scratch"); then
      echo "check.sh: gate refusal (assembly failed): the companion assembly failed partway; refusing to run a gate whose tree could not be assembled." >&2
      sh "$gate_src/scripts/assemble-gate-tree.sh" --remove "$gate_scratch" || true
      exit 1
    fi
    # From here on the scratch exists: any exit (the
    # testless refusal below, the inner run's verdict, an
    # interruption) removes it and its worktree
    # registration. The explicit removals on the paths
    # below stay; the trap's repeat of one is a no-op,
    # since the assembler's --remove tolerates a tree
    # that is already gone.
    trap 'sh "$gate_src/scripts/assemble-gate-tree.sh" --remove "$gate_scratch" || true' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    main_head=$(printf '%s\n' "$assembly_out" | sed -n 's/^main-head //p')
    companion_head=$(printf '%s\n' "$assembly_out" | sed -n 's/^companion-head //p')
    test_count=$(count_go_tests "$gate_scratch")
    echo "gate pairing: main $main_head + companion $companion_head (gate run $CRITIC_GATE_RUN_ID)"
    echo "gate assembly: $test_count Go test files in the assembled tree (companion: $companion_dir)"
    if [ "$test_count" -eq 0 ]; then
      echo "check.sh: gate refusal (testless assembled tree): the assembled tree carries no Go test files, so this gate would test nothing; refusing to print ALL GATES GREEN. Point CRITIC_COMPANION_DIR at a companion branch checkout that carries the tests." >&2
      sh "$gate_src/scripts/assemble-gate-tree.sh" --remove "$gate_scratch" || true
      exit 1
    fi
    export CRITIC_GATE_ASSEMBLED=1
    gate_rc=0
    (cd "$gate_scratch" && sh "$gate_src/scripts/check.sh") || gate_rc=$?
    sh "$gate_src/scripts/assemble-gate-tree.sh" --remove "$gate_scratch" || true
    exit $gate_rc
  fi
  # No companion checkout in play: the tree must carry
  # its own tests (the pre-adoption shape), or the same
  # refusal applies.
  test_count=$(count_go_tests .)
  if [ "$test_count" -eq 0 ]; then
    echo "check.sh: gate refusal (testless tree): this tree carries no Go test files and no companion checkout was found (CRITIC_COMPANION_DIR unset, default sibling clone absent); refusing to print ALL GATES GREEN for a gate that tests nothing." >&2
    exit 1
  fi
  echo "gate pairing: main $(git rev-parse HEAD 2>/dev/null || echo nogit) only (no companion checkout; $test_count Go test files in tree)"
fi
# Toolchain pin (Lane 5 item 4): the gate must find the Go
# toolchain in every environment that runs it (this machine,
# CI, a runner clone whose HOME is a scratch dir), so the
# location is resolved explicitly, never assumed from $HOME
# alone. CRITIC_GO_BIN wins; then a go already on PATH; then
# the known install directories. No toolchain anywhere is a
# loud failure, not a confusing "go: not found" mid-gate.
if [ -n "${CRITIC_GO_BIN:-}" ]; then
  :
elif command -v go >/dev/null 2>&1; then
  CRITIC_GO_BIN=$(dirname "$(command -v go)")
elif [ -x "$HOME/goroot/go/bin/go" ]; then
  CRITIC_GO_BIN="$HOME/goroot/go/bin"
elif [ -x /usr/local/go/bin/go ]; then
  CRITIC_GO_BIN=/usr/local/go/bin
else
  echo "check.sh: no Go toolchain found; set CRITIC_GO_BIN to its bin directory" >&2
  exit 1
fi
export PATH="$CRITIC_GO_BIN:$PATH"

# Gate run ID (Lane 6 item 8): one ID names this whole gate
# run in every line that reports it, and the Docker build
# stamps it into the image (Dockerfile, GATE_RUN_ID build
# arg), so a running server names the gate run that cleared
# it in its boot log. An ID handed in by the caller (CI, a
# release script) wins; otherwise one is minted from the
# UTC time and the git head.
if [ -z "${CRITIC_GATE_RUN_ID:-}" ]; then
  gate_head=$(git rev-parse --short HEAD 2>/dev/null || echo nogit)
  CRITIC_GATE_RUN_ID="gate-$(date -u +%Y%m%dT%H%M%SZ)-$gate_head"
fi
export CRITIC_GATE_RUN_ID
echo "gate run: $CRITIC_GATE_RUN_ID"

test -z "$(gofmt -l .)" || { echo "gofmt needs a run"; gofmt -l .; exit 1; }
go vet ./...

# Lint (Lane 6 item 8): golangci-lint over the whole module
# under the repo's .golangci.yml. The step reports in the
# three-state discipline: a missing tool is a NAMED skip,
# never a silent pass; a run with findings fails the gate.
golangci_bin=${CRITIC_GOLANGCI_BIN:-}
if [ -z "$golangci_bin" ]; then
  if command -v golangci-lint >/dev/null 2>&1; then
    golangci_bin=$(command -v golangci-lint)
  elif [ -x "$HOME/go/bin/golangci-lint" ]; then
    golangci_bin=$HOME/go/bin/golangci-lint
  fi
fi
if [ -n "$golangci_bin" ]; then
  "$golangci_bin" run ./...
  echo "lint: PASS (golangci-lint via $golangci_bin)"
else
  echo "lint: SKIP (golangci-lint not found; set CRITIC_GOLANGCI_BIN or install it under ~/go/bin): SKIPPED, NOT PASSED"
fi

# Go suite with skip accounting (Lane 5 items 6 and 10):
# the suite runs as a JSON stream so the skip reporter can
# name every test that did not run, per package. A skip the
# allowlist (scripts/check-skip-allowlist.txt) does not name
# fails the gate: a silent skip is how a gate goes green
# while proving nothing.
test_stream=$(mktemp)
trap 'rm -f "$test_stream"' EXIT
suite_rc=0
go test -json -count=1 -timeout 45m ./... > "$test_stream" || suite_rc=$?
python3 - "$test_stream" << 'PRETTY' || true
import json, sys
for line in open(sys.argv[1], errors="ignore"):
    try:
        ev = json.loads(line)
    except ValueError:
        continue
    out = ev.get("Output", "")
    if out:
        sys.stdout.write(out)
PRETTY
if [ "$suite_rc" -ne 0 ]; then
  python3 scripts/check_skip_report.py "$test_stream" || true
  echo "check.sh: the Go suite failed (exit $suite_rc)" >&2
  exit 1
fi
python3 scripts/check_skip_report.py "$test_stream"

# Race gate (Lane 5 item 7): the panel, the store, and the
# workbench command run under the race detector on every
# gate. The T-H.34 progress race lived in exactly this
# surface for weeks because the plain suite cannot see it.
echo "== race gate: cmd/workbench, internal/panel, internal/store =="
go test -race -count=1 -timeout 45m ./cmd/workbench/ ./internal/panel/ ./internal/store/

# Engine gate (Lane 5 item 6): the Rust rule engine's own
# suite. The tree exists, so its toolchain must too: a
# missing cargo is a loud failure, never a silent skip of
# the whole engine.
if [ -f engine/Cargo.toml ]; then
  echo "== engine gate: cargo test =="
  if [ -n "${CRITIC_CARGO_BIN:-}" ]; then
    :
  elif command -v cargo >/dev/null 2>&1; then
    CRITIC_CARGO_BIN=$(dirname "$(command -v cargo)")
  elif [ -x "$HOME/.cargo/bin/cargo" ]; then
    CRITIC_CARGO_BIN="$HOME/.cargo/bin"
  else
    echo "check.sh: engine tree present but no cargo found; set CRITIC_CARGO_BIN to its bin directory" >&2
    exit 1
  fi
  (cd engine && PATH="$CRITIC_CARGO_BIN:$PATH" cargo test)
fi

# App gate (Lane 5 item 6): the Flutter app's analyze and
# test. Same rule as the engine: the tree exists, so a
# missing flutter is a loud failure. CRITIC_FLUTTER_BIN
# names the pinned SDK's bin directory where it is not on
# PATH.
if [ -f flutter-app/pubspec.yaml ]; then
  echo "== app gate: flutter analyze and test =="
  if [ -n "${CRITIC_FLUTTER_BIN:-}" ]; then
    :
  elif command -v flutter >/dev/null 2>&1; then
    CRITIC_FLUTTER_BIN=$(dirname "$(command -v flutter)")
  else
    echo "check.sh: app tree present but no flutter found; set CRITIC_FLUTTER_BIN to the pinned SDK bin directory" >&2
    exit 1
  fi
  (cd flutter-app && PATH="$CRITIC_FLUTTER_BIN:$PATH" flutter analyze && PATH="$CRITIC_FLUTTER_BIN:$PATH" flutter test)
fi

python3 -c "import pathlib,sys; bad=[str(f) for f in pathlib.Path('.').rglob('*') if f.suffix in ('.go','.html','.md') and chr(0x2014) in f.read_text(errors='ignore')]; print('em dash in', bad) if bad else None; sys.exit(1 if bad else 0)"
python3 << 'SCAN'
import pathlib, sys
bad=[]
for base in ('internal','cmd'):
    for f in pathlib.Path(base).rglob('*'):
        if f.suffix in ('.go','.html'):
            for i,line in enumerate(f.read_text(errors='ignore').splitlines(),1):
                if any(0x1F300 <= ord(c) <= 0x1FAFF or 0x2600 <= ord(c) <= 0x27BF for c in line):
                    bad.append(f"{f}:{i}")
if bad: print("emoji found:", bad); sys.exit(1)
SCAN
# Package README pin (Lane 8, Critic 8, record 69): every
# internal package carries a README naming its job, its
# public surface, and its neighbors.
sh scripts/check-package-readmes.sh

echo "ALL GATES GREEN (gate run $CRITIC_GATE_RUN_ID)"
