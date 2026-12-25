#!/bin/bash
# Phone Agent manual APK build. No Gradle.
# Needs: llama.cpp already cross-compiled into ../../build/llama-android
# (see docs/RUNBOOK.md in this repo). Run: bash build.sh
set -e

APP="$HOME/workspace/phone-agent-rust/repo/app-android"

# Keystore password: read from a file outside this repo, never a
# literal in this script. Default file:
#   $HOME/workspace/phone-agent-rust/keystore-password.txt
# Override the file location with ALPHA83_KEYSTORE_PASSWORD_FILE.
# If the file is missing or empty, stop before doing any work.
KEYSTORE_PASSWORD_FILE="${ALPHA83_KEYSTORE_PASSWORD_FILE:-$HOME/workspace/phone-agent-rust/keystore-password.txt}"
if [ ! -s "$KEYSTORE_PASSWORD_FILE" ]; then
    echo "build.sh: keystore password file is missing or empty: $KEYSTORE_PASSWORD_FILE" >&2
    echo "Create that file with the keystore password as its only line (permissions 600), or set ALPHA83_KEYSTORE_PASSWORD_FILE to the file that holds it." >&2
    exit 1
fi
KEYSTORE_PASSWORD="$(cat "$KEYSTORE_PASSWORD_FILE")"
if [ -z "$KEYSTORE_PASSWORD" ]; then
    echo "build.sh: keystore password file is missing or empty: $KEYSTORE_PASSWORD_FILE" >&2
    echo "Create that file with the keystore password as its only line (permissions 600), or set ALPHA83_KEYSTORE_PASSWORD_FILE to the file that holds it." >&2
    exit 1
fi

TOOLING="$HOME/workspace/tooling"
SDK="$TOOLING/android-sdk"
NDK="$TOOLING/android-ndk-r27c"
LLAMA_SRC="$HOME/workspace/phone-agent-rust/build/llama.cpp"
LLAMA_BIN="$HOME/workspace/phone-agent-rust/build/llama-android/bin"

JDK="$(ls -d "$TOOLING"/jdk-17* 2>/dev/null | head -1)"
export JAVA_HOME="$JDK"
export PATH="$JDK/bin:$PATH"

BT="$SDK/build-tools/34.0.0"
PLATFORM="$SDK/platforms/android-34/android.jar"
CXX="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android29-clang++"

OUT="$APP/build"
rm -rf "$OUT"
mkdir -p "$OUT/classes" "$OUT/lib/arm64-v8a"

echo "== Rust core (app-core cdylib replaces the old C++ JNI bridge)"
export PATH="$HOME/.cargo/bin:$PATH"
export TMPDIR="$HOME/workspace/phone-agent-rust/scratch/tmp"
mkdir -p "$TMPDIR"
LLVM="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
CARGO_TARGET_DIR="$HOME/workspace/phone-agent-rust/scratch/target-app-core" \
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$LLVM/aarch64-linux-android29-clang" \
CC_aarch64_linux_android="$LLVM/aarch64-linux-android29-clang" \
AR_aarch64_linux_android="$LLVM/llvm-ar" \
PA_LLAMA_LIB_DIR="$LLAMA_BIN" \
    cargo build --manifest-path "$APP/../Cargo.toml" \
        -p pa-android-core --target aarch64-linux-android --release
cp "$HOME/workspace/phone-agent-rust/scratch/target-app-core/aarch64-linux-android/release/libphoneagent.so" \
   "$OUT/lib/arm64-v8a/"
# Strip our own library's static symbol table before packaging.
# The dynamic symbols the JNI loading needs stay; the static
# table is dead weight in the shipped APK (about 2.1 MB in
# 0.23.0). The feed cap release.sh enforces is 140 MiB
# (146,800,640 bytes) since David's raise of 2026-12-23.
# The llama libraries keep shipping exactly as their build
# produces them.
"$LLVM/llvm-strip" --strip-all "$OUT/lib/arm64-v8a/libphoneagent.so"
cp "$LLAMA_BIN"/libllama.so "$LLAMA_BIN"/libggml.so \
   "$LLAMA_BIN"/libggml-cpu.so "$LLAMA_BIN"/libggml-base.so \
   "$LLAMA_BIN"/libmtmd.so \
   "$LLAMA_BIN"/libllama-common.so "$LLAMA_BIN"/libpa_chat_templates.so \
   "$OUT/lib/arm64-v8a/"
# The common library (NG10 R3b) carries roughly 94 MB of
# debug symbols as built, which would break the feed cap;
# strip it and the shim like libphoneagent.so above. The
# dynamic symbols the loader needs stay.
"$LLVM/llvm-strip" --strip-all "$OUT/lib/arm64-v8a/libllama-common.so"
"$LLVM/llvm-strip" --strip-all "$OUT/lib/arm64-v8a/libpa_chat_templates.so"

echo "== resources (launcher icon)"
"$BT/aapt2" compile --dir "$APP/res" -o "$OUT/res.zip"

echo "== aapt2 link"
. "$APP/VERSION"
"$BT/aapt2" link -o "$OUT/app-unaligned.apk" \
    -I "$PLATFORM" \
    --manifest "$APP/AndroidManifest.xml" \
    --java "$OUT/gen" \
    --version-code "$VERSION_CODE" --version-name "$VERSION_NAME" \
    --min-sdk-version 29 --target-sdk-version 34 \
    "$OUT/res.zip"

echo "== javac"
javac -source 8 -target 8 -cp "$PLATFORM:$APP/libs/shizuku-api.jar:$APP/libs/shizuku-provider.jar:$APP/libs/shizuku-aidl.jar:$APP/libs/shizuku-shared.jar" -d "$OUT/classes" \
    "$APP"/src/net/itak/phoneagent/*.java \
    "$APP"/src/net/itak/phoneagent/runui/*.java \
    "$OUT"/gen/net/itak/phoneagent/R.java

echo "== d8"
"$BT/d8" --lib "$PLATFORM" --output "$OUT" "$OUT"/classes/net/itak/phoneagent/*.class \
    "$OUT"/classes/net/itak/phoneagent/runui/*.class \
    "$APP/libs/shizuku-api.jar" "$APP/libs/shizuku-provider.jar" \
    "$APP/libs/shizuku-aidl.jar" "$APP/libs/shizuku-shared.jar"

echo "== package libs and dex"
cd "$OUT"
zip -q app-unaligned.apk classes.dex
zip -q -0 app-unaligned.apk lib/arm64-v8a/*.so
cd - > /dev/null

echo "== zipalign and sign"
"$BT/zipalign" -f 4 "$OUT/app-unaligned.apk" "$OUT/app-aligned.apk"
if [ ! -f "$APP/alphaaide.keystore" ]; then
    keytool -genkeypair -keystore "$APP/alphaaide.keystore" \
        -alias alphaaide -keyalg RSA -keysize 4096 -validity 10000 \
        -storepass "$KEYSTORE_PASSWORD" -keypass "$KEYSTORE_PASSWORD" -dname "CN=AlphaAide"
fi
"$BT/apksigner" sign --ks "$APP/alphaaide.keystore" \
    --ks-pass "pass:$KEYSTORE_PASSWORD" --key-pass "pass:$KEYSTORE_PASSWORD" \
    --out "$APP/phone-agent.apk" "$OUT/app-aligned.apk"

echo "== verify"
"$BT/apksigner" verify --print-certs "$APP/phone-agent.apk" | head -3
"$BT/aapt2" dump badging "$APP/phone-agent.apk" | head -3
ls -la "$APP/phone-agent.apk"
