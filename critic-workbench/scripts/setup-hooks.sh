#!/bin/sh
# Enable the repo's git hooks (Lane 5 item 3, Critic 7,
# 2026-12-07): point core.hooksPath at the committed
# .githooks directory, so the pre-commit fast gate and the
# pre-push full gate run for this clone. Idempotent; safe
# to re-run. A fresh clone runs this once:
#
#   sh scripts/setup-hooks.sh
set -e
cd "$(git rev-parse --show-toplevel)"
git config core.hooksPath .githooks
echo "hooks enabled: core.hooksPath = $(git config --get core.hooksPath)"
echo "  pre-commit: gofmt and em dash scan over the staged set"
echo "  pre-push:   the full gate (scripts/check.sh)"
