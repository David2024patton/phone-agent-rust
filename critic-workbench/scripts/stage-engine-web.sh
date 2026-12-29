#!/bin/sh
# Stage the rule engine wasm beside the built Flutter web app
# (TODO T-I.15) so the browser host can fetch it at
# engine/critic_engine.wasm, and stage the browser host script
# itself: Flutter's web build copies web/index.html into the
# output but not arbitrary sibling files, so engine_host.js
# would otherwise be referenced by the built page and missing.
#
# Run AFTER `flutter build web`:
#
#   cd flutter-app && flutter build web --no-web-resources-cdn --release
#   cd .. && scripts/stage-engine-web.sh
#
# The artifact is the one engine/build-wasm.sh produced at
# engine/dist/critic_engine.wasm: the same bytes the server
# pins by SHA-256 and the CLI loads. It is deliberately not
# committed under flutter-app/web (a 6.7 MB binary in git);
# this script is the seam that places it in the build output.
set -eu
cd "$(dirname "$0")/.."

SRC="engine/dist/critic_engine.wasm"
DST_DIR="flutter-app/build/web/engine"
DST="$DST_DIR/critic_engine.wasm"

if [ ! -f "$SRC" ]; then
    echo "stage-engine-web.sh: $SRC not found; run engine/build-wasm.sh first" >&2
    exit 1
fi
if [ ! -d "flutter-app/build/web" ]; then
    echo "stage-engine-web.sh: flutter-app/build/web not found; run flutter build web first" >&2
    exit 1
fi
mkdir -p "$DST_DIR"
cp "$SRC" "$DST"
chmod a+r "$DST"
cp "flutter-app/web/engine_host.js" "flutter-app/build/web/engine_host.js"
chmod a+r "flutter-app/build/web/engine_host.js"
sha256sum "$DST"
echo "staged $DST and flutter-app/build/web/engine_host.js"
