#!/bin/bash
# Publish the current build to the update feed.
# Builds the APK, copies it into the phone-agent-releases checkout,
# refreshes version.json, commits and pushes. The app on David's
# phone picks the update up on its next check.
# Run: bash release.sh "notes for version.json"
set -e

APP="$HOME/workspace/phone-agent-rust/repo/app-android"
REL="$HOME/workspace/phone-agent-rust/releases"
NOTES="${1:-}"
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
# The feed carries the APK's SHA-256 fingerprint so the app can
# check the file it downloaded against the file published here.
# Older app builds ignore the field.
SHA256=$(sha256sum "$APP/phone-agent.apk" | awk '{print $1}')

cp "$APP/phone-agent.apk" "$REL/phone-agent.apk"
python3 - "$REL/version.json" "$VERSION_CODE" "$VERSION_NAME" "$BYTES" "$NOTES" "$SHA256" << 'PYEOF'
import json, sys
path, code, name, size, notes = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4]), sys.argv[5]
sha256 = sys.argv[6]
feed = {
    "versionCode": code,
    "versionName": name,
    "apkUrl": "https://raw.githubusercontent.com/David2024patton/phone-agent-releases/main/phone-agent.apk",
    "bytes": size,
    "notes": notes,
    "sha256": sha256,
}
with open(path, "w") as f:
    json.dump(feed, f, indent=2)
    f.write("\n")
PYEOF

cd "$REL"
git add -A
git -c user.name="Lulu" -c user.email="lulu@muse.ai" commit -q -m "Release $VERSION_NAME (versionCode $VERSION_CODE)"
HOME=/home/hatch GIT_SSH_COMMAND="ssh -i /home/hatch/.ssh/id_ed25519 -o IdentitiesOnly=yes -o UserKnownHostsFile=/home/hatch/.ssh/known_hosts" git push origin main
echo "Published $VERSION_NAME (versionCode $VERSION_CODE, $BYTES bytes)"
