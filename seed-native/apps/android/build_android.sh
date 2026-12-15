#!/usr/bin/env bash
# cargo ndk → jniLibs, then Gradle assembleDebug (AGP 9.5, gradle 9.9).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; WS="$HERE/../../.."
SDK="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | tail -1)}"
(cd "$WS" && cargo ndk -t arm64-v8a -P 26 -o "$HERE/app/src/main/jniLibs" build --release -p seed-native --lib)
cp "$HERE/../../fixtures/"*.wasm "$HERE/app/src/main/assets/"
echo "sdk.dir=$SDK" > "$HERE/local.properties"
GRADLE="${GRADLE:-$(ls -d "$HOME"/.gradle/wrapper/dists/gradle-9.9.2-bin/*/gradle-9.9.2/bin/gradle | head -1)}"
(cd "$HERE" && "$GRADLE" -q assembleDebug)
ls -la "$HERE/app/build/outputs/apk/debug/"
