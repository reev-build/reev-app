#!/usr/bin/env bash
# check_apk_proot.sh APK [abi]
# Fail the build if the shipping APK does not carry a usable proot runtime.
#
# Why this exists: Android 10+ refuses to execve() a file from the app's data
# directory (W^X, targetSdk 29+), so the Debian guest cannot run a binary out of
# filesDir. proot and its loader therefore have to be *native libraries* inside
# the APK, and the only executable path into the guest is
# <nativeLibraryDir>/libproot.so. Absent them the Local Debian profile is
# greyed out in Settings with no explanation, which is exactly how a released
# APK shipped without them on 2026-12-06 and cost a round of guessing.
#
# Presence is not enough, so this checks content too:
#   * all four files present under lib/<abi>/ (proot, its loader, talloc, shmem)
#   * each is an ELF for that ABI (a zero-byte or wrong-arch file passes `test -f`
#     and fails at the first guest command, on the phone, in the guest)
#   * libproot.so's DT_NEEDED rewrite landed: it must reference the shortened
#     `libtalloc.so` and `libandroidshmem.so`, never the upstream names, because
#     Android only extracts files named lib*.so from the APK (scripts/stage-proot.sh)
#
# Usage: app/android/scripts/check_apk_proot.sh <apk> [abi]     (default arm64-v8a)
set -euo pipefail

apk="${1:?usage: check_apk_proot.sh APK [abi]}"
abi="${2:-arm64-v8a}"

[ -f "$apk" ] || { echo "FAIL: no such APK: $apk" >&2; exit 1; }

# One listing, kept in memory: a piped grep -q SIGPIPEs unzip and pipefail would
# report a present file as missing.
list="$(unzip -Z1 "$apk")"

fail=0
for so in libproot.so libprootloader.so libtalloc.so libandroidshmem.so; do
  if ! grep -qx "lib/$abi/$so" <<<"$list"; then
    echo "FAIL: $apk is missing lib/$abi/$so - run scripts/stage-proot.sh before packaging, or Local Debian cannot start"
    fail=1
  fi
done
[ "$fail" -eq 0 ] || { echo "FAIL: $apk carries no proot runtime for $abi"; exit 1; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for so in libproot.so libprootloader.so libtalloc.so libandroidshmem.so; do
  unzip -p "$apk" "lib/$abi/$so" > "$work/$so"
done

python3 - "$work" "$abi" <<'PYEOF'
import pathlib, sys

work = pathlib.Path(sys.argv[1])
abi = sys.argv[2]
want_machine = {"arm64-v8a": 0xB7, "x86_64": 0x3E}[abi]
sizes = {"libproot.so": 200_000, "libprootloader.so": 12_000, "libtalloc.so": 24_000, "libandroidshmem.so": 5_000}

fail = 0
for name, floor in sizes.items():
    p = work / name
    data = p.read_bytes()
    if len(data) < floor:
        print(f"FAIL: {name} is {len(data)} bytes, below the {floor}-byte floor - truncated fetch or an empty placeholder")
        fail = 1
        continue
    if data[:4] != b"\x7fELF":
        print(f"FAIL: {name} is not an ELF file")
        fail = 1
        continue
    machine = int.from_bytes(data[18:20], "little")
    if machine != want_machine:
        print(f"FAIL: {name} is ELF machine 0x{machine:02x}, expected 0x{want_machine:02x} for {abi}")
        fail = 1
    if data[4] != 2:
        print(f"FAIL: {name} is not a 64-bit ELF (EI_CLASS={data[4]})")
        fail = 1

proot = (work / "libproot.so").read_bytes()
for want in (b"libtalloc.so\0", b"libandroidshmem.so\0"):
    if want not in proot:
        print(f"FAIL: libproot.so does not reference {want.rstrip(chr(0).encode()).decode()} - the DT_NEEDED rewrite did not land (scripts/stage-proot.sh)")
        fail = 1
for unwanted in (b"libtalloc.so.2\0", b"libandroid-shmem.so\0"):
    if unwanted in proot:
        print(f"FAIL: libproot.so still references {unwanted.rstrip(chr(0).encode()).decode()} - Android will not extract that name, so proot cannot load")
        fail = 1

sys.exit(1 if fail else 0)
PYEOF

echo "OK: $apk carries a $abi proot runtime (4 libs, ELF-checked, DT_NEEDED rewritten)"
