#!/usr/bin/env bash
# Selftest for check_apk_proot.sh.
#
# The guard exists because a released APK shipped on 2026-12-06 with no proot
# runtime inside it: the Local Debian row was greyed out on the phone, the boot
# status never said why, and nothing in the build noticed. Every case here is a
# way that can happen again: the files missing, present but for the wrong
# architecture, present but zero-filled by a failed fetch, or present with the
# upstream DT_NEEDED names that Android will not extract.
#
# Usage: app/android/scripts/check_apk_proot_selftest.sh   (exit 0 = all pass)
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
guard="$here/check_apk_proot.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

pass=0
fail=0

# mk <apk> <mode> : one arm64 APK whose proot runtime is built to <mode>.
#   good | missing | unpatched | wrongarch | truncated
mk() {
  python3 - "$1" "$2" <<'PY'
import sys, zipfile

apk, mode = sys.argv[1], sys.argv[2]

def elf(machine=0xB7, size=1000, extra=b""):
    h = bytearray(b"\x7fELF" + bytes([2, 1, 1]) + b"\0" * 9)
    h += b"\x02\x00" + machine.to_bytes(2, "little") + b"\x01\x00\x00\x00"
    h += b"\0" * 64
    data = bytes(h) + extra
    return data + b"\0" * max(0, size - len(data))

good_needed = b"libtalloc.so\0libandroidshmem.so\0$ORIGIN\0"
bad_needed = b"libtalloc.so.2\0libandroid-shmem.so\0"
termux_runpath = b"libtalloc.so\0libandroidshmem.so\0/data/data/com.termux/files/usr/lib\0"
# The same prefix, but inside paths that are not search paths: upstream's default
# PROOT_LOADER and tmp dir. A staged proot carries these and is still correct.
loader_paths = (b"libtalloc.so\0libandroidshmem.so\0$ORIGIN\0"
                b"/data/data/com.termux/files/usr/libexec/proot/loader\0"
                b"/data/data/com.termux/files/usr/tmp/\0")

libs = {
    "libproot.so": elf(size=300_000, extra=good_needed),
    "libprootloader.so": elf(size=18_000),
    "libtalloc.so": elf(size=33_000),
    "libandroidshmem.so": elf(size=7_000),
}
if mode == "unpatched":
    libs["libproot.so"] = elf(size=300_000, extra=bad_needed)
elif mode == "termux_runpath":
    libs["libproot.so"] = elf(size=300_000, extra=termux_runpath)
elif mode == "loader_paths_only":
    libs["libproot.so"] = elf(size=300_000, extra=loader_paths)
elif mode == "wrongarch":
    libs["libproot.so"] = elf(machine=0x3E, size=300_000, extra=good_needed)
elif mode == "truncated":
    libs["libproot.so"] = elf(size=100, extra=good_needed)
elif mode == "missing":
    libs = {}

entries = {f"lib/arm64-v8a/{k}": v for k, v in libs.items()}
entries["lib/arm64-v8a/libapp.so"] = elf(size=5000)
entries["lib/arm64-v8a/libreev_android.so"] = elf(size=5000)
with zipfile.ZipFile(apk, "w", zipfile.ZIP_STORED) as z:
    for k, v in entries.items():
        z.writestr(k, v)
PY
}

expect() {
  local name="$1" want="$2" apk="$3" out rc
  out="$("$guard" "$apk" arm64-v8a 2>&1)"; rc=$?
  if [ "$want" = ok ] && [ $rc -ne 0 ]; then
    echo "FAIL [$name]: expected pass, got rc=$rc: $out"; fail=$((fail+1)); return
  fi
  if [ "$want" = fail ] && [ $rc -eq 0 ]; then
    echo "FAIL [$name]: expected a refusal, got pass: $out"; fail=$((fail+1)); return
  fi
  pass=$((pass+1))
}

mk "$tmp/good.apk" good
expect "a staged proot runtime passes" ok "$tmp/good.apk"

# The regression itself: a shipping APK with no proot in it at all.
mk "$tmp/missing.apk" missing
expect "an APK with no proot runtime is refused" fail "$tmp/missing.apk"

# Present but unusable: the three ways a file can be there and still be wrong.
mk "$tmp/unpatched.apk" unpatched
expect "an unrewritten DT_NEEDED is refused" fail "$tmp/unpatched.apk"
mk "$tmp/wrongarch.apk" wrongarch
expect "an x86_64 proot in the arm64 dir is refused" fail "$tmp/wrongarch.apk"
mk "$tmp/truncated.apk" truncated
expect "a placeholder libproot.so is refused" fail "$tmp/truncated.apk"

# The 2026-12-06 device failure: names rewritten, RUNPATH left at Termux's prefix.
# Every other check passes; the linker cannot find a library that is packaged next
# to the executable.
mk "$tmp/termux-runpath.apk" termux_runpath
expect "a Termux RUNPATH is refused" fail "$tmp/termux-runpath.apk"

# And the other half of that rule: the Termux prefix appears in paths that are not
# search paths - upstream's default loader and tmp dir - so a bare substring scan
# refuses a correctly staged proot. Measured on the real binary, this is the first
# thing the check did wrong.
mk "$tmp/loader-paths.apk" loader_paths_only
expect "a Termux loader path with an \$ORIGIN RUNPATH passes" ok "$tmp/loader-paths.apk"

# A file that is not a file at all.
: > "$tmp/notzip.apk"
expect "a non-APK is refused" fail "$tmp/notzip.apk"

echo "check_apk_proot selftest: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
