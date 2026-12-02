#!/usr/bin/env bash
# Builds libreev_android_smoke.so for arm64-v8a (16 KB page aligned) and copies it to the instrumented-test jniLibs.
# Needs: NDK r27+ in $NDK, rustup toolchain from rust-toolchain.toml (1.90.0) with target aarch64-linux-android.
# Optional second ABI x86_64 for the emulator: ABIS="aarch64 x86_64" (needs that rust target too).
set -euo pipefail
: "${NDK:?set NDK to the NDK root}"
OUT="${1:-android-app/app/src/androidTest/jniLibs}"
T="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
API=26
for abi in ${ABIS:-aarch64}; do
  case $abi in
    aarch64) triple=aarch64-linux-android; dir=arm64-v8a; up=AARCH64_LINUX_ANDROID ;;
    x86_64)  triple=x86_64-linux-android;  dir=x86_64;    up=X86_64_LINUX_ANDROID ;;
  esac
  export "CC_${triple//-/_}=$T/${triple}${API}-clang" "AR_${triple//-/_}=$T/llvm-ar" "CARGO_TARGET_${up}_LINKER=$T/${triple}${API}-clang"
  cargo build --release --target "$triple" -p reev-android-smoke
  mkdir -p "$OUT/$dir"
  cp "target/$triple/release/libreev_android_smoke.so" "$OUT/$dir/"
  "$T/llvm-readelf" -lW "$OUT/$dir/libreev_android_smoke.so" | awk '/LOAD/ && $NF != "0x4000" {bad=1} END{exit bad}' || { echo "LOAD segment not 16 KB aligned"; exit 1; }
done
echo "ok -> $OUT"
