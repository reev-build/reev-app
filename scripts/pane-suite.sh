#!/usr/bin/env bash
#
# pane-suite.sh - run the reev_session_pane test suite in memory-sized shards.
#
# WHY THIS EXISTS
# A whole-suite `flutter test` in packages/reev_session_pane does not fit on a
# lane box. The suite is 77 files and about 1000 tests; the Dart frontend
# server it spawns reaches ~873 MB resident and ~1.28 GB virtual, and on a
# 1993 MB box with no swap the kernel kills it:
#
#   oom-kill: ... global_oom ... task=dart:frontend_s
#   Out of memory: Killed process (dart:frontend_s) anon-rss:873008kB
#
# When that happens flutter_tools does not fail. It keeps the last line it
# printed, usually "loading <some test file>", and waits for a child that is
# gone. No output, no disk writes, near-zero CPU. Every lane that reads that
# as a hang has read it correctly as a symptom and wrongly as the cause: the
# suite is not hanging, it was killed.
#
# That mistake is not hypothetical and it is not rare. Two separate readers
# diagnosed this exact signature as a hang on the same night before anyone
# asked the kernel what it killed. The signature of a hang and the signature of
# a killed child are the same signature; only dmesg tells them apart.
#
# READ THIS BEFORE CALLING IT A HANG
# The health signal is not the %CPU of the flutter_tools parent. That process
# is idle by design while its children compile and test, so a low number on it
# means nothing either way. The two signals that do mean something are:
#   1. the timer flutter test prints ("MM:SS +passed ~skipped") - if it stops
#      advancing, the run is stuck, and the last line names the file it was on;
#   2. whether a flutter_tester child of that run exists. A parent with no
#      child and a frozen timer means the child died, not that it is thinking.
# Then ask the kernel, which names what it killed:
#   dmesg | grep -E "oom-kill|Out of memory: Killed"
# If it says dart:frontend_s, this script's shard size is too large for the box
# or something else was building at the same time. Neither is a code defect.
#
# USAGE
#   scripts/pane-suite.sh <shard-index> [shard-count]
#   scripts/pane-suite.sh 1 4
#
# Shard index is 1-based. Without a count, the script uses as many shards as
# needed for 16 files each (77 files -> 5 shards). 16 files per shard is the
# size measured green on a 1 CPU / 1993 MB box: 35s to 72s per shard, peak RSS
# well inside the ceiling. Shards are contiguous slices of the alphabetically
# sorted test list, so the same index always runs the same files.
#
# Exits nonzero if any test in the shard fails, and says so distinctly from a
# shard that was killed, so a lane can tell a red from a dead box.

set -uo pipefail

SHARD_SIZE="${PANE_SHARD_SIZE:-16}"

die() { printf 'pane-suite: %s\n' "$1" >&2; exit 2; }

INDEX="${1:-}"
COUNT="${2:-}"

[[ -n "$INDEX" ]] || die "usage: scripts/pane-suite.sh <shard-index> [shard-count]"
[[ "$INDEX" =~ ^[0-9]+$ ]] || die "shard index must be a positive integer, got '$INDEX'"
[[ "$INDEX" -ge 1 ]] || die "shard index is 1-based, got '$INDEX'"

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG="$REPO/packages/reev_session_pane"
[[ -d "$PKG/test" ]] || die "no test directory at $PKG/test"

# The full, sorted test list. Kept in one place so index -> files is stable.
mapfile -t ALL < <(cd "$PKG" && ls test/*_test.dart 2>/dev/null | sort)
[[ ${#ALL[@]} -gt 0 ]] || die "no *_test.dart files under $PKG/test"

if [[ -z "$COUNT" ]]; then
  COUNT=$(( (${#ALL[@]} + SHARD_SIZE - 1) / SHARD_SIZE ))
fi
[[ "$COUNT" =~ ^[0-9]+$ ]] || die "shard count must be a positive integer, got '$COUNT'"
[[ "$COUNT" -ge 1 ]] || die "shard count must be at least 1, got '$COUNT'"
[[ "$INDEX" -le "$COUNT" ]] || die "shard index $INDEX is outside 1..$COUNT"

# Contiguous slice, so two lanes running the same index never overlap and every
# file lands in exactly one shard when all shards are run.
TOTAL=${#ALL[@]}
START=$(( (INDEX - 1) * TOTAL / COUNT ))
END=$(( INDEX * TOTAL / COUNT ))
FILES=("${ALL[@]:START:END-START}")
[[ ${#FILES[@]} -gt 0 ]] || die "shard $INDEX/$COUNT is empty (nothing to run)"

printf 'pane-suite: shard %s/%s, %s of %s files, %s tests listed\n' \
  "$INDEX" "$COUNT" "${#FILES[@]}" "$TOTAL" "$(cd "$PKG" && ls "${FILES[@]}" | wc -l)"
printf 'pane-suite: flutter %s\n' "$(command -v flutter || echo 'NOT ON PATH')"
printf 'pane-suite: watch the timer and the flutter_tester child, not the parent CPU\n'

cd "$PKG" || die "cannot cd to $PKG"

set -o pipefail
flutter test "${FILES[@]}" 2>&1 | tee "/tmp/pane-shard-${INDEX}-of-${COUNT}.log"
rc=${PIPESTATUS[0]}

# A green exit is only trustworthy if every file in the shard actually loaded.
# A run whose compile child was killed can stop early and still leave the files
# it never reached unreported, which is a green with less coverage than asked
# for. Count the loads rather than trusting the exit code alone.
LOG="/tmp/pane-shard-${INDEX}-of-${COUNT}.log"
LOADED=$(grep -cE 'loading .*_test\.dart' "$LOG" || true)

if [[ "$rc" -eq 0 && "$LOADED" -lt ${#FILES[@]} ]]; then
  printf 'pane-suite: shard %s/%s exited 0 but loaded %s of %s files - not a green.\n' \
    "$INDEX" "$COUNT" "$LOADED" "${#FILES[@]}" >&2
  printf 'pane-suite: treat as a killed run, not a pass. dmesg | grep -E "oom-kill|Out of memory: Killed"\n' >&2
  exit 1
fi

if [[ "$rc" -eq 0 ]]; then
  printf 'pane-suite: shard %s/%s green (%s files loaded, timer ended at: %s)\n' \
    "$INDEX" "$COUNT" "$LOADED" "$(grep -oE '^[0-9]{2}:[0-9]{2}' "$LOG" | tail -1)"
  exit 0
fi

# Distinguish "the tests failed" from "the box killed the run", because the
# second is not a red and must not be reported as one.
if grep -qE "loading .*_test\.dart" "/tmp/pane-shard-${INDEX}-of-${COUNT}.log" &&
   ! grep -qE "Some tests failed|\[E\]" "/tmp/pane-shard-${INDEX}-of-${COUNT}.log"; then
  printf 'pane-suite: shard %s/%s ended with no failing test named - suspect a killed child, not a red.\n' "$INDEX" "$COUNT" >&2
  printf 'pane-suite: dmesg | grep -E "oom-kill|Out of memory: Killed"\n' >&2
fi
printf 'pane-suite: shard %s/%s FAILED (exit %s)\n' "$INDEX" "$COUNT" "$rc" >&2
exit "$rc"
