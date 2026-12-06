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
#   * libproot.so's RUNPATH points at $ORIGIN, not at Termux's prefix. Upstream
#     proot is built with RUNPATH /data/data/com.termux/files/usr/lib, which does
#     not exist on a phone running this app, and the linker resolves DT_NEEDED
#     from RUNPATH, LD_LIBRARY_PATH and the system paths - never from the
#     executable's own directory. A build that rewrites the names but not the
#     RUNPATH passes every check above and then dies on the device with
#     CANNOT LINK EXECUTABLE: library "libtalloc.so" not found, which is exactly
#     what shipped on 2026-12-06.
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

# RUNPATH. Read as bytes rather than by parsing .dynamic: the linker reads the same
# bytes, and a guard that needs an ELF parser to agree with the loader is a guard
# that can be right while the phone is wrong.
TERMUX_PREFIX = b"/data/data/com.termux/files/usr/lib"
def carries_termux_runpath(data):
    """The prefix as a whole path component, not as the front of another path.

    A plain substring scan is wrong here, and it was wrong on the first run of this
    check: the same binary legitimately carries
    /data/data/com.termux/files/usr/libexec/proot/loader (upstream's default
    PROOT_LOADER, which the app overrides through the environment) and
    /data/data/com.termux/files/usr/tmp/, so the bare prefix matched a string that is
    not a search path at all and the guard refused a correctly staged proot. A RUNPATH
    is a colon-separated list of directories, so the prefix is only a search path when
    the byte after it is NUL (end of string) or ':' (next entry).
    """
    i = data.find(TERMUX_PREFIX)
    while i != -1:
        nxt = data[i + len(TERMUX_PREFIX):i + len(TERMUX_PREFIX) + 1]
        if nxt in (b"\0", b":"):
            return True
        i = data.find(TERMUX_PREFIX, i + 1)
    return False

if carries_termux_runpath(proot):
    print("FAIL: libproot.so still carries RUNPATH " + TERMUX_PREFIX.decode() + " - that directory does not exist on a phone running this app, so the linker cannot find libtalloc.so even though it is packaged next to it")
    fail = 1
if b"$ORIGIN" not in proot:
    print("FAIL: libproot.so has no $ORIGIN RUNPATH - stage-proot.sh must rewrite RUNPATH to $ORIGIN in the same pass as DT_NEEDED, or the guest cannot start")
    fail = 1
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
