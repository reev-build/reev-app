#!/usr/bin/env bash
# Selftest for check_apk_abis.sh.
#
# The guard decides debug or release from the APK's file name, and a wrong
# choice there is silent: a release APK classified as debug has no libapp.so in
# its allowlist, so its own AOT library is reported as unknown and a good build
# goes red. That is exactly what happened to reev-x64-demo-release.apk on
# emu-debug-apks run 47538281169. This builds throwaway APKs with known lib/
# trees, runs the guard on each, and asserts the verdict and the mode it picked.
#
# Usage: app/android/scripts/check_apk_abis_selftest.sh   (exit 0 = all pass)
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
guard="$here/check_apk_abis.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

pass=0
fail=0

# mk <path> <lib/entry>... : a zip with exactly those entries, ~2 KB of filler
# so the dead-gap check has something to measure.
mk() {
  local apk="$1"; shift
  python3 - "$apk" "$@" <<'PY'
import sys, zipfile
apk, entries = sys.argv[1], sys.argv[2:]
with zipfile.ZipFile(apk, "w", zipfile.ZIP_DEFLATED) as z:
    for e in entries:
        z.writestr(e, b"x" * 2048)
PY
}

# expect <name> <want-status ok|fail> <want-mode-or-empty> <apk> <abi-list>
expect() {
  local name="$1" want="$2" want_mode="$3" apk="$4" abis="$5" out rc
  out="$("$guard" "$apk" "$abis" 2>&1)"; rc=$?
  if [ "$want" = ok ] && [ $rc -ne 0 ]; then
    echo "FAIL [$name]: expected pass, got rc=$rc: $out"; fail=$((fail+1)); return
  fi
  if [ "$want" = fail ] && [ $rc -eq 0 ]; then
    echo "FAIL [$name]: expected a refusal, got pass: $out"; fail=$((fail+1)); return
  fi
  if [ -n "$want_mode" ] && ! grep -q "mode=$want_mode " <<<"$out"; then
    echo "FAIL [$name]: expected mode=$want_mode, got: $out"; fail=$((fail+1)); return
  fi
  pass=$((pass+1))
}

x64_debug="lib/x86_64/libflutter.so lib/x86_64/libreev_android.so lib/x86_64/libdartjni.so"
x64_release="lib/x86_64/libapp.so lib/x86_64/libdartjni.so lib/x86_64/libflutter.so lib/x86_64/libreev_android.so"
arm_release="lib/arm64-v8a/libapp.so lib/arm64-v8a/libdartjni.so lib/arm64-v8a/libflutter.so lib/arm64-v8a/libreev_android.so"

# 1. A linux-gates demo fixture: debug build under another name.
mk "$tmp/reev-demo-session.apk" $x64_debug
expect "demo fixture is debug" ok debug "$tmp/reev-demo-session.apk" x86_64

# 2. The regression: a release build whose name carries -demo-.
mk "$tmp/reev-x64-demo-release.apk" $x64_release
expect "demo release is release" ok release "$tmp/reev-x64-demo-release.apk" x86_64

# 3. The plain release and debug builds, which must keep their modes.
mk "$tmp/reev-x64-release.apk" $x64_release
expect "x64 release is release" ok release "$tmp/reev-x64-release.apk" x86_64
mk "$tmp/reev-x64-debug.apk" $x64_debug
expect "x64 debug is debug" ok debug "$tmp/reev-x64-debug.apk" x86_64
mk "$tmp/reev-arm64-release.apk" $arm_release
expect "arm64 release is release" ok release "$tmp/reev-arm64-release.apk" arm64-v8a

# 4. A release APK with no libapp.so is a real failure, not a naming one.
mk "$tmp/reev-x64-release.apk" lib/x86_64/libflutter.so lib/x86_64/libreev_android.so
expect "release without libapp.so is refused" fail "" "$tmp/reev-x64-release.apk" x86_64

# 5. A debug APK carrying libapp.so is still refused.
mk "$tmp/reev-x64-debug.apk" $x64_release
expect "debug carrying libapp.so is refused" fail "" "$tmp/reev-x64-debug.apk" x86_64

# 6. A stray second ABI is still refused (the libdartjni.so incident).
mk "$tmp/reev-x64-release.apk" $x64_release lib/arm64-v8a/libdartjni.so
expect "second ABI is refused" fail "" "$tmp/reev-x64-release.apk" x86_64

echo "check_apk_abis selftest: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
