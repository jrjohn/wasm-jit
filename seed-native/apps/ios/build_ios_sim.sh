#!/usr/bin/env bash
# Build SeedDemo.app for the iOS simulator with plain swiftc (no Xcode project):
# Rust staticlib (aarch64-apple-ios-sim) + UniFFI Swift bindings + App.swift.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; CRATE="$HERE/../.."; WS="$CRATE/.."
OUT="${1:-$HERE/build}"; APP="$OUT/SeedDemo.app"
SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
cargo build --release -p seed-native --lib --target aarch64-apple-ios-sim --manifest-path "$WS/Cargo.toml"
mkdir -p "$OUT/ffi" "$APP"
cp "$CRATE/bindings/seed_nativeFFI.h" "$OUT/ffi/"
sed 's/^module seed_nativeFFI/module seed_nativeFFI/' "$CRATE/bindings/seed_nativeFFI.modulemap" > "$OUT/ffi/module.modulemap"
xcrun -sdk iphonesimulator swiftc -target arm64-apple-ios17.0-simulator -sdk "$SDK" -O \
  -module-name SeedDemo -parse-as-library -I "$OUT/ffi" \
  "$CRATE/bindings/seed_native.swift" "$HERE/SeedDemo/App.swift" \
  -L "$WS/target/aarch64-apple-ios-sim/release" -lseed_native -o "$APP/SeedDemo"
cp "$HERE/SeedDemo/Info.plist" "$APP/"
cp "$CRATE/fixtures/homepage-light.wasm" "$CRATE/fixtures/homepage-dark.wasm" "$APP/"
codesign -s - -f "$APP" >/dev/null 2>&1
echo "$APP"
