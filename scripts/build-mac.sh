#!/bin/bash
# Universal static lib (arm64 + x86_64) → paceline_coreFFI.xcframework + Swift
# bindings, copied into swift-demo. Safe to run again.
#   CARGO_TARGET_DIR   cargo's build folder (default: ./target)
#   PACELINE_CORE_OUT  where the xcframework and bindings go (default: $CARGO_TARGET_DIR/mac)
set -euo pipefail
CALLER=$PWD
cd "$(dirname "$0")/.."
ROOT=$PWD
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
[[ $CARGO_TARGET_DIR = /* ]] || CARGO_TARGET_DIR="$CALLER/$CARGO_TARGET_DIR"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
OUT="${PACELINE_CORE_OUT:-$CARGO_TARGET_DIR/mac}"
[[ $OUT = /* ]] || OUT="$CALLER/$OUT"
LIB=libpaceline_core.a
start=$(date +%s)

for t in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --lib --target "$t"
done
rm -rf "$OUT" && mkdir -p "$OUT/headers" "$OUT/swift"
lipo -create "$CARGO_TARGET_DIR"/{aarch64,x86_64}-apple-darwin/release/$LIB -output "$OUT/$LIB"
lipo -info "$OUT/$LIB"

# Swift bindings from the built library (UniFFI library mode).
cargo run --quiet --release --features cli --bin uniffi-bindgen -- generate \
  --library "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/libpaceline_core.dylib" \
  --language swift --no-format --out-dir "$OUT/swift"
cp "$OUT/swift/paceline_coreFFI.h" "$OUT/headers/"
# Must be named exactly module.modulemap, or the import fails.
cp "$OUT/swift/paceline_coreFFI.modulemap" "$OUT/headers/module.modulemap"

XCF="$OUT/paceline_coreFFI.xcframework"
xcodebuild -create-xcframework -library "$OUT/$LIB" -headers "$OUT/headers" -output "$XCF" >/dev/null

# Into the demo package.
mkdir -p swift-demo && rm -rf swift-demo/paceline_coreFFI.xcframework
cp -R "$XCF" swift-demo/
mkdir -p swift-demo/Sources/PacelineCore
cp "$OUT/swift/paceline_core.swift" swift-demo/Sources/PacelineCore/

echo "universal .a: $(stat -f %z "$OUT/$LIB") bytes"
echo "out: $OUT"
echo "build-mac: $(( $(date +%s) - start )) s"
