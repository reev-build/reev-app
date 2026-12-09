#!/usr/bin/env bash
# Builds libreev_android.so from backend/ (Rust workspace) and stages it into
# the Flutter app's jniLibs. Needs: ANDROID_NDK_HOME (r26+), rustup targets
# aarch64-linux-android + x86_64-linux-android, cargo-ndk.
# arm64-v8a = physical devices (release APK); x86_64 = emulator (debug APK).
set -euo pipefail
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/app/android/app/src/main/jniLibs"
rustup target add aarch64-linux-android x86_64-linux-android
command -v cargo-ndk >/dev/null || cargo install cargo-ndk
cd "$ROOT/backend"
# Build the config CI ships. codemagic.yaml builds reev-android with `--no-default-features` (the
# all-Rust APK: no Node, no reev-supervisor hub feature); this script used to build the default
# `node` config, so a local green meant a different thing than a CI green. Override with
# REEV_ANDROID_FEATURES (unset = the shipping config, empty = cargo defaults, or e.g.
# `--features=node`) when you deliberately want another config - and the echo says which one ran.
FEATURES="${REEV_ANDROID_FEATURES--no-default-features}"
echo "build-native: reev-android ${FEATURES:-<cargo default: node>}"
# shellcheck disable=SC2086  # $FEATURES is a flag list on purpose
cargo ndk -t arm64-v8a -t x86_64 -o "$OUT" build --release -p reev-android $FEATURES
# A cargo-ndk run the kernel kills leaves the previous .so sitting here, and the APK
# build packages whatever is in this directory without rebuilding Rust - so a green
# APK can carry Rust that was never compiled. Measured on 2026-12-10: a SIGKILLed
# rustc leaves target/ byte-identical, and `flutter build apk` never looks at mtimes.
# This is where the app will read those files, so this is where freshness is asserted.
"$ROOT/scripts/artifact-fresh.sh" "$OUT/arm64-v8a" "$OUT/x86_64" "$ROOT/backend/crates" "$ROOT/backend/Cargo.lock"
ls -la "$OUT/arm64-v8a/" "$OUT/x86_64/"
