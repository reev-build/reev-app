#!/usr/bin/env bash
# check_apk_abis.sh APK "abi1[ abi2 ...]"
# Fail the build if the APK's lib/ tree does not contain EXACTLY the expected ABI
# directories, if a required .so is missing, or if an unknown .so appears.
# Dec 2026: a stray lib/arm64-v8a/libdartjni.so made the x64 APK installable on arm64
# phones, which then died at launch with no useful log. This is the permanent guard.
#
# Debug APKs differ from release: no libapp.so (JIT, Dart runs from the kernel
# snapshot) and Flutter embeds libVkLayer_khronos_validation.so. Both are normal.
set -euo pipefail

apk="${1:?usage: check_apk_abis.sh APK \"abi1[ abi2]\"}"
expected="${2:?expected ABI list}"

case "$apk" in
  # The emulator demo APKs are debug builds under another name. The pattern is
  # the fixture name itself, reev-demo-<screen>.apk, with a leading * so it also
  # matches when the guard is handed a path rather than a bare name. A bare
  # `*-demo-*.apk` matched a release demo too (reev-x64-demo-release.apk) and
  # gave it the debug allowlist, so its own libapp.so came back as an unknown
  # library: emu-debug-apks run 47538281169, job apk-x64 (x64-demo).
  *-debug.apk|*reev-demo-*.apk)
    mode=debug
    required="libflutter.so libreev_android.so"
    allowed_extra="libdartjni.so libVkLayer_khronos_validation.so"
    ;;
  *)
    mode=release
    required="libapp.so libdartjni.so libflutter.so libreev_android.so"
    # The four below are the proot runtime scripts/stage-proot.sh stages into jniLibs for the
    # Debian guest. They are named one by one rather than matched by a pattern: this list is how a
    # library that arrives without a reason gets noticed, so it stays exact.
    allowed_extra="libVkLayer_khronos_validation.so libproot.so libprootloader.so libtalloc.so libandroidshmem.so"
    ;;
esac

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

# Every .so in the APK must be required or explicitly allowed for this mode.
known="$(printf '%s\n' $required $allowed_extra | sort -u)"
for entry in $(printf '%s\n' "$list" | grep '^lib/.*\.so$' || true); do
  so="$(basename "$entry")"
  if ! grep -qx "$so" <<<"$known"; then
    echo "FAIL: $apk carries unknown native library $entry"
    fail=1
  fi
done

for abi in $expected; do
  for so in $required; do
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
echo "OK: $apk mode=$mode ABIs=[$(printf '%s' "$have" | tr '\n' ' ')] required .so present per ABI, no unknown libraries"

# Dead-gap guard: an incremental in-place zip rewrite can delete entries from
# the central directory while leaving their bytes in the file. Everything
# above checks the directory; this checks the file. Healthy overhead (local
# headers, alignment padding, signing block, central directory) measured at
# ~335 KB on the universal debug APK; the limit is 1 MiB.
python3 - "$apk" <<'PYEOF'
import os, sys, zipfile
apk = sys.argv[1]
with zipfile.ZipFile(apk) as z:
    csum = sum(i.compress_size for i in z.infolist())
overhead = os.path.getsize(apk) - csum
if overhead > 1048576:
    print(
        f"check_apk_abis: {apk}: {overhead} bytes outside its zip entries "
        f"(limit 1048576): dead bytes from an in-place rewrite; delete the "
        f"output APK and rebuild",
        file=sys.stderr,
    )
    sys.exit(1)
PYEOF
