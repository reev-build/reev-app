#!/usr/bin/env bash
#
# artifact-fresh.sh - refuse to read an artifact that is older than the source it was built from.
#
# WHY THIS EXISTS
# A build the kernel kills mid-flight does not remove what the last successful build
# left behind. Measured on a 1 CPU / 1993 MB box on 2026-12-10:
#
#   - rustc SIGKILLed inside `cargo test`: cargo exits 101 ("signal: 9, SIGKILL"), and
#     the previous test binary is still at target/debug/deps/<crate>-<hash>, same sha,
#     same mtime, and still prints its old verdict when run by path.
#   - the Dart frontend server SIGKILLed inside `flutter build bundle`: flutter exits 1
#     with "Failed to build bundle.", and build/flutter_assets/kernel_blob.bin is
#     byte-identical to the previous build's, mtime unchanged.
#
# So a build command someone watches is safe: it fails loudly. An artifact that is
# *read by path* is not. A consumer that packages or runs that path without building
# it in the same step gets a green for code that was never compiled, and nothing in
# its log looks wrong.
#
# WHAT IT CHECKS
# The artifact must be newer than every input it is built from. That is the question
# cargo and gradle ask at the build site, asked again where the artifact is consumed,
# so a kill cannot slip past it. A rebuild that changes nothing still passes: the
# artifact is already newer than its sources. A build that died after the sources
# changed does not.
#
# USAGE
#   scripts/artifact-fresh.sh <artifact> <input> [<input>...]
#   scripts/artifact-fresh.sh app/android/app/src/main/jniLibs/arm64-v8a backend/src backend/Cargo.lock
#
# A directory on either side means "the newest file inside it".
# Exit 0 fresh, 2 stale or missing, 64 bad usage.
set -uo pipefail

newest() { # path -> newest mtime with fraction on stdout, nothing when empty
  local p="$1"
  if [ -d "$p" ]; then
    find "$p" -type f -printf '%T@\n' 2>/dev/null | sort -n | tail -1
  elif [ -f "$p" ]; then
    find "$p" -maxdepth 0 -printf '%T@\n' 2>/dev/null
  fi | awk -F. 'NF { printf "%s.%s\n", $1, substr($2 "000000", 1, 6) }'
}

newer() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }

[ "$#" -ge 1 ] || { echo "usage: scripts/artifact-fresh.sh <artifact> <input> [<input>...]" >&2; exit 64; }
ART="$1"; shift
[ "$#" -ge 1 ] || { echo "usage: scripts/artifact-fresh.sh <artifact> <input> [<input>...]" >&2; exit 64; }

[ -e "$ART" ] || {
  echo "artifact-fresh: STALE - $ART does not exist, so this build produced nothing to read." >&2
  exit 2
}
A="$(newest "$ART")"
[ -n "$A" ] || {
  echo "artifact-fresh: STALE - $ART holds no files, so this build produced nothing to read." >&2
  exit 2
}

NEWEST=0; WHERE=""
for i in "$@"; do
  [ -e "$i" ] || { echo "artifact-fresh: no such input: $i" >&2; exit 64; }
  t="$(newest "$i")"
  [ -n "$t" ] || continue
  if newer "$t" "$NEWEST"; then NEWEST="$t"; WHERE="$i"; fi
done

if newer "$NEWEST" "$A"; then
  printf 'artifact-fresh: STALE - %s (mtime %s) is older than %s (mtime %s).\n' "$ART" "$A" "$WHERE" "$NEWEST" >&2
  printf 'artifact-fresh: the build that would have refreshed it did not finish. Do not read this artifact as the output of this build.\n' >&2
  exit 2
fi

printf 'artifact-fresh: %s is current (mtime %s >= %s at %s)\n' "$ART" "$A" "$NEWEST" "$WHERE"
exit 0
