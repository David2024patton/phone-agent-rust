#!/bin/bash
# Publish the current build to the update feed.
# Builds the APK, uploads it to the feed door on David's own
# server, refreshes version.json there, and reads both files
# back over HTTPS to prove what the phone will get. The app on
# David's phone picks the update up on its next check.
# Run: bash release.sh "notes for version.json"
set -e

APP="$HOME/workspace/phone-agent-rust/repo/app-android"
FEED_DIR="/home/server/alpha83-feed/files"
SSH_CONFIG="/home/hatch/.ssh/ts/config"
VERSION_URL="https://pulse.itak.live/feed/version.json"
APK_URL="https://pulse.itak.live/feed/phone-agent.apk"
NOTES="${1:-}"
# The feed size cap: the largest APK this script will publish.
# It began as the old GitHub feed's 100 MiB (104,857,600 byte)
# file limit and stayed as discipline after the feed moved to
# David's own server in 0.36.8. David raised it to 140 MiB on
# 2026-12-23 ("Raise the cap to 140 MB and ship it as built")
# for the documents release: the module measured 133,777,386
# bytes built whole, and no subset of the roster he ordered
# fit under the old cap. David raised it to 150 MiB on
# 2026-12-28 for the 0.36.124 rollup build, which measured
# 147,376,537 bytes. A build over this cap stops the
# release with a plain message; raising it again is a
# deliberate call, never a silent step.
FEED_APK_MAX_BYTES=157286400
# Real notes are part of the release: the update pop-up on
# David's phone shows this text, and a placeholder shipped
# once (0.23.0, "New build."). Refuse to publish without
# real notes naming what changed.
if [ -z "$NOTES" ] || [ "$NOTES" = "New build." ]; then
    echo "release.sh: refusing to publish without real release notes." >&2
    echo "Pass them as the first argument: bash release.sh \"what changed, in plain words\"" >&2
    exit 1
fi

# Keystore password preflight: build.sh reads the password from
# a file outside this repo (see app-android/SIGNING.md). Check it
# here too so a release stops with a plain message naming the
# file, instead of failing partway through the publish flow.
# Override the file location with ALPHA83_KEYSTORE_PASSWORD_FILE.
KEYSTORE_PASSWORD_FILE="${ALPHA83_KEYSTORE_PASSWORD_FILE:-$HOME/workspace/phone-agent-rust/keystore-password.txt}"
if [ ! -s "$KEYSTORE_PASSWORD_FILE" ]; then
    echo "release.sh: keystore password file is missing or empty: $KEYSTORE_PASSWORD_FILE" >&2
    echo "Create that file with the keystore password as its only line (permissions 600), or set ALPHA83_KEYSTORE_PASSWORD_FILE to the file that holds it." >&2
    exit 1
fi

bash "$APP/build.sh" > /dev/null
. "$APP/VERSION"
BYTES=$(stat -c %s "$APP/phone-agent.apk")
if [ "$BYTES" -gt "$FEED_APK_MAX_BYTES" ]; then
    echo "release.sh: refusing to publish: the APK is $BYTES bytes, over the feed cap of $FEED_APK_MAX_BYTES bytes." >&2
    echo "The cap is raised deliberately, by David's call, never silently. Nothing was uploaded." >&2
    exit 1
fi
# The feed carries the APK's SHA-256 fingerprint so the app can
# check the file it downloaded against the file published here.
# Older app builds ignore the field.
SHA256=$(sha256sum "$APP/phone-agent.apk" | awk '{print $1}')

# Temp files for this run: the version.json to upload, the
# version.json read back from the door, and the APK read back
# from the door. All three go away when the script exits.
VERSION_JSON=$(mktemp)
REMOTE_VERSION_JSON=$(mktemp)
REMOTE_APK=$(mktemp)
trap 'rm -f "$VERSION_JSON" "$REMOTE_VERSION_JSON" "$REMOTE_APK"' EXIT

python3 - "$VERSION_JSON" "$VERSION_CODE" "$VERSION_NAME" "$BYTES" "$NOTES" "$SHA256" << 'PYEOF'
import json, sys
path, code, name, size, notes = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4]), sys.argv[5]
sha256 = sys.argv[6]
feed = {
    "versionCode": code,
    "versionName": name,
    "apkUrl": "https://pulse.itak.live/feed/phone-agent.apk",
    "bytes": size,
    "notes": notes,
    # The release page the update pop-up links to (NG36).
    # The feed directory itself is the release's home on
    # the server door; the field must exist or the link
    # cannot render.
    "releaseUrl": "https://pulse.itak.live/feed/",
    "sha256": sha256,
}
with open(path, "w") as f:
    json.dump(feed, f, indent=2)
    f.write("\n")
PYEOF

# Upload the APK first and version.json last, so no client ever
# reads a version.json pointing at a half written APK. The APK
# upload takes about 2 to 3 minutes.
scp -F "$SSH_CONFIG" "$APP/phone-agent.apk" "ts-server:$FEED_DIR/phone-agent.apk"
scp -F "$SSH_CONFIG" "$VERSION_JSON" "ts-server:$FEED_DIR/version.json"
# Uploaded files land with mode 660 and nginx then answers 403.
# Loosen both files to 644 on the server. This step is not
# optional.
ssh -F "$SSH_CONFIG" ts-server "chmod 644 $FEED_DIR/phone-agent.apk $FEED_DIR/version.json"

# Read the feed back over HTTPS and check it against the local
# build. A mismatch here means the phone would get something
# other than what was just built, so stop loudly.
curl -fsSL "$VERSION_URL" -o "$REMOTE_VERSION_JSON"
REMOTE_CODE=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["versionCode"])' "$REMOTE_VERSION_JSON")
REMOTE_BYTES=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["bytes"])' "$REMOTE_VERSION_JSON")
REMOTE_SHA256=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["sha256"])' "$REMOTE_VERSION_JSON")
if [ "$REMOTE_CODE" != "$VERSION_CODE" ]; then
    echo "release.sh: verification failed: feed versionCode is $REMOTE_CODE, local build is $VERSION_CODE." >&2
    exit 1
fi
if [ "$REMOTE_BYTES" != "$BYTES" ]; then
    echo "release.sh: verification failed: feed bytes is $REMOTE_BYTES, local build is $BYTES." >&2
    exit 1
fi
if [ "$REMOTE_SHA256" != "$SHA256" ]; then
    echo "release.sh: verification failed: feed sha256 is $REMOTE_SHA256, local build is $SHA256." >&2
    exit 1
fi

# Download the whole APK over HTTPS, about 134 MB, and check it
# too. A size or fingerprint check on the local file alone would
# not prove the door is serving the right bytes.
curl -fsSL "$APK_URL" -o "$REMOTE_APK"
REMOTE_APK_BYTES=$(stat -c %s "$REMOTE_APK")
REMOTE_APK_SHA256=$(sha256sum "$REMOTE_APK" | awk '{print $1}')
if [ "$REMOTE_APK_BYTES" != "$BYTES" ]; then
    echo "release.sh: verification failed: downloaded APK is $REMOTE_APK_BYTES bytes, local build is $BYTES bytes." >&2
    exit 1
fi
if [ "$REMOTE_APK_SHA256" != "$SHA256" ]; then
    echo "release.sh: verification failed: downloaded APK sha256 is $REMOTE_APK_SHA256, local build is $SHA256." >&2
    exit 1
fi

echo "Published $VERSION_NAME (versionCode $VERSION_CODE, $BYTES bytes) to $APK_URL"
