#!/usr/bin/env bash
# Copyright (c) 2026 Paul Lambert
# SPDX-License-Identifier: MIT
#
# Builds TrilliumDSP.xcframework for iOS (device), universal iOS Simulator
# (arm64 + x86_64), and universal macOS (arm64 + x86_64).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/build}"
XCFRAMEWORK_PATH="$OUT_DIR/TrilliumDSP.xcframework"
HEADERS_DIR="$ROOT_DIR/crates/trillium-dsp-ffi/include"

TARGETS=(
  "aarch64-apple-ios"
  "aarch64-apple-ios-sim"
  "x86_64-apple-ios"
  "aarch64-apple-darwin"
  "x86_64-apple-darwin"
)

echo "Installing required Rust targets..."
for t in "${TARGETS[@]}"; do
  rustup target add "$t"
done

echo "Building trillium-dsp-ffi static libraries..."
for t in "${TARGETS[@]}"; do
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p trillium-dsp-ffi --release --target "$t"
done

mkdir -p "$OUT_DIR/macos-universal" "$OUT_DIR/ios-sim-universal"
lipo -create   "$ROOT_DIR/target/aarch64-apple-darwin/release/libtrillium_dsp_ffi.a"   "$ROOT_DIR/target/x86_64-apple-darwin/release/libtrillium_dsp_ffi.a"   -output "$OUT_DIR/macos-universal/libtrillium_dsp_ffi.a"

lipo -create   "$ROOT_DIR/target/aarch64-apple-ios-sim/release/libtrillium_dsp_ffi.a"   "$ROOT_DIR/target/x86_64-apple-ios/release/libtrillium_dsp_ffi.a"   -output "$OUT_DIR/ios-sim-universal/libtrillium_dsp_ffi.a"

rm -rf "$XCFRAMEWORK_PATH"
xcodebuild -create-xcframework   -library "$ROOT_DIR/target/aarch64-apple-ios/release/libtrillium_dsp_ffi.a"   -headers "$HEADERS_DIR"   -library "$OUT_DIR/ios-sim-universal/libtrillium_dsp_ffi.a"   -headers "$HEADERS_DIR"   -library "$OUT_DIR/macos-universal/libtrillium_dsp_ffi.a"   -headers "$HEADERS_DIR"   -output "$XCFRAMEWORK_PATH"

echo "Built $XCFRAMEWORK_PATH"
