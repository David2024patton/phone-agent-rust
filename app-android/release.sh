#!/bin/bash
# Publish the current build to the update feed.
# Builds the APK, copies it into the phone-agent-releases checkout,
# refreshes version.json, commits and pushes. The app on David's
# phone picks the update up on its next check.
# Run: bash release.sh "notes for version.json"
set -e

APP="$HOME/workspace/phone-agent-rust/repo/app-android"
REL="$HOME/workspace/phone-agent-rust/releases"
NOTES="${1:-New build.}"

bash "$APP/build.sh" > /dev/null
. "$APP/VERSION"
BYTES=$(stat -c %s "$APP/phone-agent.apk")

cp "$APP/phone-agent.apk" "$REL/phone-agent.apk"
python3 - "$REL/version.json" "$VERSION_CODE" "$VERSION_NAME" "$BYTES" "$NOTES" << 'PYEOF'
import json, sys
path, code, name, size, notes = sys.argv[1], int(sys.argv[2]), sys.argv[3], int(sys.argv[4]), sys.argv[5]
feed = {
    "versionCode": code,
    "versionName": name,
    "apkUrl": "https://raw.githubusercontent.com/David2024patton/phone-agent-releases/main/phone-agent.apk",
    "bytes": size,
    "notes": notes,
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
