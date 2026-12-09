#!/usr/bin/env bash
#
# artifact-fresh_selftest.sh - prove artifact-fresh.sh refuses a stale artifact and
# passes a current one, including the exact shape of a killed build.
#
# A guard nobody has watched refuse is a guard nobody knows. Each case below builds
# the mtimes it needs, runs the real script, and asserts the exit code.
set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GUARD="$HERE/artifact-fresh.sh"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

fails=0
check() { # name want-exit got-exit
  if [ "$2" = "$3" ]; then
    printf 'ok   %-52s exit %s\n' "$1" "$3"
  else
    printf 'FAIL %-52s want exit %s, got %s\n' "$1" "$2" "$3" >&2
    fails=$((fails + 1))
  fi
}

# --- case 1: artifact newer than its source -> fresh
mkdir -p "$WORK/c1"; : > "$WORK/c1/src.rs"; : > "$WORK/c1/art.so"
touch -d '2026-12-09 20:00:00' "$WORK/c1/src.rs"
touch -d '2026-12-09 20:05:00' "$WORK/c1/art.so"
"$GUARD" "$WORK/c1/art.so" "$WORK/c1/src.rs" >/dev/null 2>&1; check "current artifact passes" 0 $?

# --- case 2: source edited after the artifact was built -> stale
touch -d '2026-12-09 20:10:00' "$WORK/c1/src.rs"
"$GUARD" "$WORK/c1/art.so" "$WORK/c1/src.rs" >/dev/null 2>&1; check "source newer than artifact is refused" 2 $?

# --- case 3: the kill shape - build 1 wrote the artifact, source edited, build 2 died
mkdir -p "$WORK/c3"; : > "$WORK/c3/art.so"
touch -d '2026-12-09 20:00:00' "$WORK/c3/art.so"
mkdir -p "$WORK/c3/src"; : > "$WORK/c3/src/lib.rs"
touch -d '2026-12-09 20:00:30' "$WORK/c3/src/lib.rs"
"$GUARD" "$WORK/c3/art.so" "$WORK/c3/src" >/dev/null 2>&1; check "directory of sources newer than artifact refused" 2 $?
touch -d '2026-12-09 20:01:00' "$WORK/c3/art.so"
"$GUARD" "$WORK/c3/art.so" "$WORK/c3/src" >/dev/null 2>&1; check "same tree after a finished build passes" 0 $?

# --- case 4: nothing was produced
"$GUARD" "$WORK/never-built.so" "$WORK/c1/src.rs" >/dev/null 2>&1; check "missing artifact is refused" 2 $?
mkdir -p "$WORK/c4/empty"
"$GUARD" "$WORK/c4/empty" "$WORK/c1/src.rs" >/dev/null 2>&1; check "empty artifact directory is refused" 2 $?

# --- case 5: a directory artifact is judged by its newest file
mkdir -p "$WORK/c5/jni"
: > "$WORK/c5/jni/libreev_android.so"; : > "$WORK/c5/jni/other.so"
touch -d '2026-12-09 20:00:00' "$WORK/c5/jni/libreev_android.so"
touch -d '2026-12-09 20:05:00' "$WORK/c5/jni/other.so"
: > "$WORK/c5/src.rs"; touch -d '2026-12-09 20:02:00' "$WORK/c5/src.rs"
"$GUARD" "$WORK/c5/jni" "$WORK/c5/src.rs" >/dev/null 2>&1; check "directory artifact newer than source passes" 0 $?
touch -d '2026-12-09 20:09:00' "$WORK/c5/src.rs"
"$GUARD" "$WORK/c5/jni" "$WORK/c5/src.rs" >/dev/null 2>&1; check "directory artifact older than source refused" 2 $?

# --- case 6: usage
"$GUARD" >/dev/null 2>&1; check "no arguments is a usage error" 64 $?
"$GUARD" "$WORK/c1/art.so" >/dev/null 2>&1; check "artifact with no inputs is a usage error" 64 $?
"$GUARD" "$WORK/c1/art.so" "$WORK/nope.rs" >/dev/null 2>&1; check "unknown input is a usage error" 64 $?

if [ "$fails" -ne 0 ]; then
  printf 'artifact-fresh_selftest: %s case(s) FAILED\n' "$fails" >&2
  exit 1
fi
printf 'artifact-fresh_selftest: all cases passed\n'
