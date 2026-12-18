#!/bin/bash
# Host dylib + C# bindings (uniffi-bindgen-cs) for cs-demo. Safe to run again.
# Mac-only trial: no Windows DLL here (that needs a Windows build, not cargo-xwin).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Library/Caches/paceline-core/target}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
start=$(date +%s)

cargo build --release --lib
DYLIB="$CARGO_TARGET_DIR/release/libpaceline_core.dylib"
rm -rf cs-demo/generated && mkdir -p cs-demo/generated
uniffi-bindgen-cs --library --no-format --out-dir cs-demo/generated "$DYLIB"
cp "$DYLIB" cs-demo/generated/

echo "dylib: $(stat -f %z "$DYLIB") bytes ($(lipo -archs "$DYLIB"))"
echo "build-cs: $(( $(date +%s) - start )) s"
