#!/bin/sh
# Companion branch assembly (Companion Branch Adoption,
# Group 0): materialize the tree a gate actually runs
# against: a main checkout at the head being gated, with
# the companion branch's files copied over it at their
# repo-relative paths.
#
# Why this exists: the repo's tests and fixtures live on
# the standing companion branch (the lab branch), not on
# main, and Go compiles a package's tests only from the
# test files sitting inside that package's own directory,
# so the suite can only run in a tree that holds both
# halves at once. The overlay copies files and never
# commits, so the assembled tree's git HEAD stays main's
# head: the runner self proof (TestRunWorkbenchRepoItself)
# asserts the pack stamp equals that HEAD, and every
# repo-relative path the tests climb to resolves exactly
# as it does in a plain checkout.
#
# Usage:
#   sh scripts/assemble-gate-tree.sh COMPANION_DIR DEST_DIR
#     COMPANION_DIR  a checkout of the companion branch,
#                    or any directory whose files overlay
#                    at their relative paths (an empty
#                    directory overlays nothing).
#     DEST_DIR       the scratch tree to create; the path
#                    must not exist yet (its parent must).
#                    On success the script prints two
#                    lines on stdout:
#                      main-head <sha>
#                      companion-head <sha|none>
#                    and leaves DEST_DIR in place.
#   sh scripts/assemble-gate-tree.sh --remove DEST_DIR
#     Remove a tree this script created (a registered
#     worktree of the source repo) and prune the registry.
#
# The source tree is the checkout this script lives in:
# the gates run the copy of the script that sits in the
# main side being gated, and the main side is that
# checkout. The base is a detached git worktree at the
# head being gated, so the assembled tree is a real git
# tree (tests read HEAD and climb repo-relative paths)
# holding exactly the tracked files of that head.
set -e

script_dir=$(cd "$(dirname "$0")" && pwd)
src=$(cd "$script_dir/.." && pwd)

if [ "${1:-}" = "--remove" ]; then
  dest=${2:?assemble-gate-tree: --remove needs the tree to remove}
  if ! git -C "$src" worktree remove --force "$dest" 2>/dev/null; then
    rm -rf "$dest"
    git -C "$src" worktree prune
  fi
  exit 0
fi

companion=${1:?assemble-gate-tree: needs the companion directory}
dest=${2:?assemble-gate-tree: needs the destination directory}

main_head=$(git -C "$src" rev-parse HEAD)
companion_head=none
if [ -e "$companion/.git" ]; then
  companion_head=$(git -C "$companion" rev-parse HEAD 2>/dev/null || echo none)
fi

# The base: a detached worktree at the head being gated.
# worktree add prints its progress on stderr; stdout
# stays reserved for the two head lines.
git -C "$src" worktree add --detach "$dest" "$main_head" >/dev/null

# The overlay: the companion checkout's tracked files,
# at their repo-relative paths, copied (never committed)
# over the base. A companion that is not a git checkout
# contributes whatever plain files it holds (the gate's
# negative control points at an empty directory, which
# overlays nothing).
if [ -d "$companion" ]; then
  if [ -e "$companion/.git" ]; then
    (cd "$companion" && git ls-files -z | tar --null -cf - -T -) | (cd "$dest" && tar -xf -)
  elif [ -n "$(ls -A "$companion")" ]; then
    (cd "$companion" && tar -cf - .) | (cd "$dest" && tar -xf -)
  fi
fi

echo "main-head $main_head"
echo "companion-head $companion_head"
