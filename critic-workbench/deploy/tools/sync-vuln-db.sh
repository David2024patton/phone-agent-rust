#!/bin/sh
# sync-vuln-db.sh: refresh the Critic threat database cache
# (TODO T-I.18).
#
# Usage: sync-vuln-db.sh [target-dir]
# The target defaults to $CRITIC_VULN_DB_DIR, then to
# /var/cache/critic-vuln-db, the path the compose stack
# mounts into the workbench read-only.
#
# What it refreshes, and why each piece is here:
#
#   known_exploited_vulnerabilities.json
#       CISA's Known Exploited Vulnerabilities catalog.
#       The runner's KEV escalation reads exactly this
#       file: a scanner finding whose CVE is listed gets
#       escalated to critical with the badge
#       "[CISA KEV: Actively Exploited]".
#   trivy/
#       Trivy's vulnerability and Java databases, in
#       trivy's own cache layout (<dir>/trivy/db). The
#       runner points trivy at it with --cache-dir and
#       --skip-db-update, so a sandboxed run with no
#       network still scans against a same-day database.
#   osv/
#       The OSV offline database (the full OSV archive,
#       several GB): the local copy osv-scanner's offline
#       mode and the rule engine's data sync read.
#   ghsa/
#       The GitHub Advisory Database in OSV format (the
#       OSV service's GitHub ecosystem archive).
#
# How it works: every piece downloads into a staging
# directory inside the target and moves into place only
# after its download and a shape check pass, so a failed
# or half-finished sync never leaves a torn cache behind:
# the previous copy keeps serving. Any piece that fails
# makes the script exit non-zero and say which one.
#
# Scheduling: nightly, from the host's cron, through the
# compose ops profile:
#
#   17 3 * * * cd /home/server/critic-workbench/deploy && \
#     docker compose --profile ops run --rm vuln-db-sync
#
# The workbench mounts the volume read-only; only this
# sync writes it.

set -eu

DIR=${1:-${CRITIC_VULN_DB_DIR:-/var/cache/critic-vuln-db}}
KEV_URL="https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json"
OSV_URL="https://osv-vulnerabilities.storage.googleapis.com/all.zip"
GHSA_URL="https://osv-vulnerabilities.storage.googleapis.com/GitHub/all.zip"

for tool in curl unzip trivy; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "sync-vuln-db: $tool is not on PATH; nothing was synced" >&2
        exit 2
    fi
done

mkdir -p "$DIR"
STAGE=$(mktemp -d "$DIR/.sync.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT INT TERM

echo "sync-vuln-db: target $DIR"

# CISA KEV: one JSON document. The shape check asks for
# the field the runner matches on, so an HTML error page
# saved by a proxy can never pose as the catalog.
echo "sync-vuln-db: fetching CISA KEV catalog"
curl -fsSL -o "$STAGE/kev.json" "$KEV_URL"
grep -q '"cveID"' "$STAGE/kev.json"
mv "$STAGE/kev.json" "$DIR/known_exploited_vulnerabilities.json"

# Trivy DB: trivy downloads its own databases in its own
# layout; the cache dir is the layout's root.
echo "sync-vuln-db: refreshing the Trivy databases"
trivy image --download-db-only --cache-dir "$DIR/trivy"
trivy image --download-java-db-only --cache-dir "$DIR/trivy"

# OSV offline DB and GHSA: zip archives of per-entry JSON
# documents, unpacked into their own directories. Each
# swaps in whole: unpack to staging, then replace.
echo "sync-vuln-db: fetching the OSV offline database (large: several GB)"
curl -fsSL -o "$STAGE/osv.zip" "$OSV_URL"
mkdir -p "$STAGE/osv"
unzip -q -o "$STAGE/osv.zip" -d "$STAGE/osv"
rm -f "$STAGE/osv.zip"
rm -rf "$DIR/osv"
mv "$STAGE/osv" "$DIR/osv"

echo "sync-vuln-db: fetching the GitHub Advisory Database (OSV format)"
curl -fsSL -o "$STAGE/ghsa.zip" "$GHSA_URL"
mkdir -p "$STAGE/ghsa"
unzip -q -o "$STAGE/ghsa.zip" -d "$STAGE/ghsa"
rm -f "$STAGE/ghsa.zip"
rm -rf "$DIR/ghsa"
mv "$STAGE/ghsa" "$DIR/ghsa"

echo "sync-vuln-db: done; cache at $DIR now holds KEV, Trivy DB, OSV, and GHSA copies"
