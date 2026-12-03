#!/usr/bin/env bash
# check_apk_abis.sh APK "abi1[ abi2 ...]"
# Fail the build if the APK's lib/ tree does not contain EXACTLY the expected ABI
# directories, or if any expected ABI misses one of the four required .so files.
# Dec 2026: a stray lib/arm64-v8a/libdartjni.so made the x64 APK installable on arm64
# phones, which then died at launch with no useful log. This is the permanent guard.
set -euo pipefail

apk="${1:?usage: check_apk_abis.sh APK \"abi1[ abi2]\"}"
expected="${2:?expected ABI list}"

# One listing, kept in memory: a piped grep -q SIGPIPEs unzip and pipefail would
# misreport a found file as missing.
list="$(unzip -Z1 "$apk")"

want="$(printf '%s\n' $expected | sort -u)"
have="$(printf '%s\n' "$list" | grep '^lib/' | cut -d/ -f2 | sort -u || true)"

fail=0

extra="$(comm -13 <(printf '%s\n' "$want") <(printf '%s\n' "$have") || true)"
missing="$(comm -23 <(printf '%s\n' "$want") <(printf '%s\n' "$have") || true)"

if [ -n "$extra" ]; then
  echo "FAIL: $apk carries unexpected ABI lib dirs:" $(printf '%s' "$extra" | sed 's/^/lib\//')
  fail=1
fi
if [ -n "$missing" ]; then
  echo "FAIL: $apk is missing expected ABI lib dirs:" $(printf '%s' "$missing" | sed 's/^/lib\//')
  fail=1
fi

for abi in $expected; do
  for so in libapp.so libdartjni.so libflutter.so libreev_android.so; do
    if ! grep -qx "lib/$abi/$so" <<<"$list"; then
      echo "FAIL: $apk missing lib/$abi/$so"
      fail=1
    fi
  done
done

if [ "$fail" -ne 0 ]; then
  echo "FAIL: $apk lib/ contents:"
  printf '%s\n' "$list" | grep '^lib/' || echo "  (no lib/ entries at all)"
  exit 1
fi
echo "OK: $apk ABIs=[$(printf '%s' "$have" | tr '\n' ' ')] all four .so present per ABI"
