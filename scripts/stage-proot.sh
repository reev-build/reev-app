#!/usr/bin/env bash
# Stage the proot runtime into jniLibs so the app can run a Debian rootfs without root.
#
# Why this exists: Android 10+ refuses to exec a file from the app's data dir (W^X), so proot and
# its loader must be *native libraries* inside the APK. The rootfs is data and stays out of this
# script entirely. The reference does the same thing (scripts/build-mobile-toolchain.mjs), including
# the DT_NEEDED rewrite: proot links `libtalloc.so.2` and `libandroid-shmem.so`, and Android only
# extracts files named `lib*.so` from the APK, so those names have to be shortened in-place before
# packaging. Shorter names only - an ELF string cannot grow without rebuilding the file.
#
# RUNPATH is rewritten in the same pass, and it is the half that a phone actually died on: upstream
# Termux proot is built with RUNPATH /data/data/com.termux/files/usr/lib, which does not exist on a
# phone running this app. The linker resolves DT_NEEDED from DT_RUNPATH, LD_LIBRARY_PATH and the
# system paths; it never searches the executable's own directory, and an Android app process carries
# no LD_LIBRARY_PATH. So the libs were packaged right next to the executable and still could not be
# found: "CANNOT LINK EXECUTABLE ... library libtalloc.so not found". $ORIGIN makes the binary find
# its siblings wherever it is installed, with no environment to get wrong. check_apk_proot.sh reads
# these bytes back and refuses the Termux prefix or a missing $ORIGIN.
#
# Sources are the official Termux aarch64 packages, pinned by sha256. Verified on 2026-12-05:
#   proot 5.1.107.104      116360 B  deecd14c8f2e05f2235d9edddc211ba288033091e10dbc06c0619a5af6f064db
#   libtalloc 2.5.0         34036 B  556591f43bb773ad8777e1a29522640866a55f95dab71914418b94a8c58ad5a7
#   libandroid-shmem 0.7     7216 B  0da3a24d558b93c92bcf8d611e0826a99ff96e396b148e6cdf33b47c47c57ff6
# Staged sizes: libproot.so 295928, libprootloader.so 18136, libtalloc.so 33592,
# libandroidshmem.so 14432 (the .deb is 7216 B; the .so inside it is 14432) - about 362 KB per ABI. All four are 16 KB page aligned (0x4000).
#
# Usage: scripts/stage-proot.sh [--check]
#   --check  stage into a temp dir and report, without touching jniLibs
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ABI="${ABI:-arm64-v8a}"
# Default source is the vendored set in vendor/termux/ (no network at build time). TERMUX_MIRROR is the
# explicit opt-in to download from a mirror instead, and refreshes the vendored files in place.
VENDOR="$REPO_ROOT/vendor/termux"
MIRROR="${TERMUX_MIRROR:-}"
OUT="${OUT:-$REPO_ROOT/app/android/app/src/main/jniLibs/$ABI}"
CHECK=0
[ "${1:-}" = "--check" ] && CHECK=1 && OUT="$(mktemp -d)"

PROOT_VER="5.1.107.104"; PROOT_SHA="deecd14c8f2e05f2235d9edddc211ba288033091e10dbc06c0619a5af6f064db"
PROOT_PATH="pool/main/p/proot/proot_${PROOT_VER}_aarch64.deb"
TALLOC_VER="2.5.0"; TALLOC_SHA="556591f43bb773ad8777e1a29522640866a55f95dab71914418b94a8c58ad5a7"
TALLOC_PATH="pool/main/libt/libtalloc/libtalloc_${TALLOC_VER}_aarch64.deb"
SHMEM_VER="0.7"; SHMEM_SHA="0da3a24d558b93c92bcf8d611e0826a99ff96e396b148e6cdf33b47c47c57ff6"
SHMEM_PATH="pool/main/liba/libandroid-shmem/libandroid-shmem_${SHMEM_VER}_aarch64.deb"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

fetch() { # path sha out
  local path="$1" sha="$2" out="$3" name; name="$(basename "$path")"
  if [ -n "$MIRROR" ]; then
    mkdir -p "$VENDOR"
    curl -fsSL -o "$VENDOR/$name.part" "$MIRROR/$path"
    mv "$VENDOR/$name.part" "$VENDOR/$name"
  fi
  [ -f "$VENDOR/$name" ] || { echo "missing vendored $VENDOR/$name (set TERMUX_MIRROR to download it)" >&2; exit 1; }
  local got; got="$(sha256sum "$VENDOR/$name" | cut -d' ' -f1)"
  [ "$got" = "$sha" ] || { echo "sha256 mismatch for $name: got $got want $sha" >&2; exit 1; }
  cp "$VENDOR/$name" "$out"
}

extract_deb() { # deb destdir
  local deb="$1" dest="$2"
  mkdir -p "$dest"
  ( cd "$dest" && ar x "$deb" && tar xf data.tar.* )
}

echo "staging proot into $OUT"
fetch "$PROOT_PATH"   "$PROOT_SHA"   "$WORK/proot.deb"
fetch "$TALLOC_PATH"  "$TALLOC_SHA"  "$WORK/talloc.deb"
fetch "$SHMEM_PATH"   "$SHMEM_SHA"   "$WORK/shmem.deb"

extract_deb "$WORK/proot.deb"  "$WORK/proot"
extract_deb "$WORK/talloc.deb" "$WORK/talloc"
extract_deb "$WORK/shmem.deb"  "$WORK/shmem"

TERMUX_USR="data/data/com.termux/files/usr"
mkdir -p "$OUT"
cp "$WORK/proot/$TERMUX_USR/bin/proot"              "$OUT/libproot.so"
cp "$WORK/proot/$TERMUX_USR/libexec/proot/loader"   "$OUT/libprootloader.so"
cp "$WORK/talloc/$TERMUX_USR/lib/libtalloc.so.$TALLOC_VER" "$OUT/libtalloc.so"
# libandroid-shmem ships as libandroid-shmem.so; the staged name must start with lib and end .so
cp "$WORK/shmem/$TERMUX_USR/lib/libandroid-shmem.so" "$OUT/libandroidshmem.so"

python3 - "$OUT" <<'PY'
import sys, pathlib
out = pathlib.Path(sys.argv[1])
# (file, old, new): new must be no longer than old (NUL padding keeps the ELF valid).
REWRITES = {
    "libproot.so": [
        ("libtalloc.so.2", "libtalloc.so"),
        ("libandroid-shmem.so", "libandroidshmem.so"),
        # The search path, not the names. Same pass, same rule: shorter or equal, NUL padded.
        ("/data/data/com.termux/files/usr/lib", "$ORIGIN"),
    ],
}
for name, pairs in REWRITES.items():
    p = out / name
    data = bytearray(p.read_bytes())
    for old, new in pairs:
        assert len(new) <= len(old), f"{new} longer than {old}"
        needle = old.encode() + b"\0"
        if needle not in data:
            raise SystemExit(f"{name}: {old} not found - refusing to ship an unpatched proot")
        data = data.replace(needle, new.encode() + b"\0" * (len(old) - len(new)) + b"\0")
    p.write_bytes(bytes(data))
    print(f"patched DT_NEEDED in {name}")
PY

chmod 0755 "$OUT"/libproot.so "$OUT"/libprootloader.so
for f in libproot.so libprootloader.so libtalloc.so libandroidshmem.so; do
  printf '  %-22s %8s B\n' "$f" "$(stat -c%s "$OUT/$f")"
done
# A wrong soname silently breaks the first proot call, so assert the rewrite landed.
for want in libtalloc.so libandroidshmem.so; do
  grep -qa "$want" "$OUT/libproot.so" || { echo "libproot.so still missing $want" >&2; exit 1; }
done
echo "proot staged into $OUT"
