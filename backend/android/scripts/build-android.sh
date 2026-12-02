#!/usr/bin/env bash
# UNTESTED (no NDK in the authoring sandbox). Builds libreev_android.so for arm64 and stages it.
# Needs: ANDROID_NDK_HOME (r26+), rustup target aarch64-linux-android, cargo-ndk.
# Blocked until the terminal service stops depending on portable-pty/termios (no android support).
set -euo pipefail
: "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME}"
OUT="${1:-../flutter_app/android/app/src/main/jniLibs}"
rustup target add aarch64-linux-android
command -v cargo-ndk >/dev/null || cargo install cargo-ndk
cd "$(dirname "$0")/../.."
cargo ndk -t arm64-v8a -o "$OUT" build --release -p reev-android
ls -la "$OUT/arm64-v8a/"
