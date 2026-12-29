#!/bin/sh
# critic-engine pre-commit hook (TODO T-I.15).
#
# Runs the Critic rule engine over the files staged for this
# commit and blocks the commit when a finding reaches the
# configured severity. The staged content is what is judged,
# not the working tree: each staged file is read out of the
# index into a scratch tree that mirrors the repo paths, so
# findings name the paths the commit will carry.
#
# Install (from the repo root of the project to protect):
#
#   ln -s /path/to/cortex-critic-workbench/scripts/critic-engine-pre-commit.sh .git/hooks/pre-commit
#
# or copy the file to .git/hooks/pre-commit and chmod +x it.
#
# Configuration, all through the environment:
#
#   CRITIC_ENGINE_BIN     critic-engine binary
#                         (default: critic-engine on PATH)
#   CRITIC_ENGINE_WASM_PATH
#                         critic_engine.wasm location
#                         (default: the CLI's own resolution)
#   CRITIC_ENGINE_BUNDLE  rules bundle JSON downloaded from
#                         /api/admin/engine/bundle.json
#                         (default: the module's seed rules)
#   CRITIC_ENGINE_FAIL_ON severity that blocks the commit:
#                         critical, high, medium, low, never
#                         (default: high)
#
# Exit status is the CLI's: 1 blocks the commit with the
# findings printed, 2 prints the error and also blocks (a
# hook that cannot judge must not wave the commit through).

set -u

BIN="${CRITIC_ENGINE_BIN:-critic-engine}"
FAIL_ON="${CRITIC_ENGINE_FAIL_ON:-high}"

if ! command -v "$BIN" >/dev/null 2>&1; then
    echo "critic-engine hook: binary '$BIN' not found; set CRITIC_ENGINE_BIN" >&2
    exit 2
fi

STAGED="$(git diff --cached --name-only --diff-filter=ACM)"
if [ -z "$STAGED" ]; then
    exit 0
fi

SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT INT TERM

# Stage the index content, path for path.
printf '%s\n' "$STAGED" | while IFS= read -r f; do
    [ -n "$f" ] || continue
    mkdir -p "$SCRATCH/$(dirname "$f")"
    git show ":$f" > "$SCRATCH/$f"
done

ARGS=""
if [ -n "${CRITIC_ENGINE_BUNDLE:-}" ]; then
    ARGS="$ARGS -bundle $CRITIC_ENGINE_BUNDLE"
fi
if [ -n "${CRITIC_ENGINE_WASM_PATH:-}" ]; then
    ARGS="$ARGS -wasm $CRITIC_ENGINE_WASM_PATH"
fi

cd "$SCRATCH" || exit 2
# shellcheck disable=SC2086
"$BIN" $ARGS -fail-on "$FAIL_ON" -run-id pre-commit .
STATUS=$?
if [ "$STATUS" -ne 0 ]; then
    echo "critic-engine hook: commit blocked (engine exit $STATUS, fail-on $FAIL_ON)" >&2
fi
exit "$STATUS"
