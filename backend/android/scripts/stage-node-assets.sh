#!/usr/bin/env bash
# UNTESTED. Copies the Node runtime pieces out of the original REEV tree into the Flutter android module.
# Usage: stage-node-assets.sh <REEV_ORIG_ROOT> <FLUTTER_ANDROID_APP_DIR>
set -euo pipefail
SRC="$1/packages/mobile/android/app/src/main"; DST="$2/src/main"
mkdir -p "$DST/jniLibs/arm64-v8a" "$DST/assets"
# libnode.so (51 MB), ICU data, crypto, busybox/curl: executed from nativeLibraryDir (Android 10+ forbids exec from filesDir)
cp -v "$SRC"/jniLibs/arm64-v8a/*.so "$DST/jniLibs/arm64-v8a/"
# server bundle, CLI bundle (zcode.cjs), web build: extracted to filesDir/node-assets at first run
cp -rv "$SRC/assets/node-assets" "$DST/assets/"
echo "Also set in app/build.gradle: packagingOptions { jniLibs { useLegacyPackaging = true } } (libs must be extracted to disk)"
