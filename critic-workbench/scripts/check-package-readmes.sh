#!/bin/sh
# Package README pin (Lane 8, Critic 8, record 69): every
# package under internal/ carries a README.md naming its job,
# its public surface, and its neighbors. A package without
# one fails the gate by name; the count of missing READMEs
# must be zero.
set -e
missing=0
for d in internal/*/; do
  # Only directories holding non-test Go files are packages.
  found=0
  for f in "$d"*.go; do
    case "$f" in
      *_test.go) ;;
      *) found=1 ;;
    esac
  done
  if [ "$found" -eq 1 ] && [ ! -f "$d/README.md" ]; then
    echo "package without a README: $d" >&2
    missing=$((missing + 1))
  fi
done
if [ "$missing" -ne 0 ]; then
  echo "check-package-readmes: $missing package(s) missing a README" >&2
  exit 1
fi
echo "package READMEs: PASS (every internal package carries one)"
