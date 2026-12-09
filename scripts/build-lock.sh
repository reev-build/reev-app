#!/usr/bin/env bash
#
# build-lock.sh - run one heavy build at a time on a lane box.
#
# WHY THIS EXISTS
# A lane box here has 1 CPU, 1993 MB RAM and zero swap. One heavy build alone
# is already near the ceiling: the Dart frontend server reaches ~873 MB
# resident and ~1.28 GB virtual, and a peak of 638 MB was measured for a
# three-file flutter test run. Two of those at once is 2 x 873 MB against
# 1993 MB, which is arithmetic rather than a probability, and the kernel
# settles it by killing one of them:
#
#   oom-kill: ... global_oom ... task=dart:frontend_s
#   Out of memory: Killed process (dart:frontend_s) anon-rss:873008kB
#
# The asymmetry is what decides this: a killed lane loses an hour of work and
# cannot tell a dead run from a slow one, while a queued lane loses minutes and
# is told exactly what it is waiting for. So builds queue here instead of dying.
#
# READ THIS BEFORE CALLING A STALLED RUN A HANG
# When a build's child is killed by the kernel the tool does not fail, it
# waits: flutter_tools keeps the last line it printed, usually "loading <some
# test file>", with no child, no output, no disk writes and near-zero CPU. The
# health signal is not the %CPU of the tool's parent process, which is idle by
# design while children work. The two signals that mean something are:
#   1. the timer the tool prints ("MM:SS +passed ~skipped"); if it stops
#      advancing the run is stuck, and the last line names the file it was on;
#   2. whether the tool has a live child (flutter_tester for flutter). A parent
#      with no child and a frozen timer means the child died.
# Then ask the kernel, which names what it killed:
#   dmesg | grep -E "oom-kill|Out of memory: Killed"
# And do not claim a test result from this run unless the exit code is 0 and
# the log shows the tree it claims to have tested was compiled. A result from
# an artifact built earlier is a result about source that is not in the tree.
#
# USAGE
#   scripts/build-lock.sh cargo test --locked -p reev-extensions
#   scripts/build-lock.sh flutter test test/new_task_lazy_test.dart
#   BUILD_LOCK_TIMEOUT=120 scripts/build-lock.sh cargo check
#
# Everything after the script name is run as given, with its own exit code
# passed through. The lock is per box (default /tmp/reev-heavy-build.lock,
# override with BUILD_LOCK), so two lanes on one box queue and lanes on
# different boxes do not wait for each other.
#
# If the lock cannot be taken within BUILD_LOCK_TIMEOUT seconds (default 900),
# the script exits 75 (EX_TEMPFAIL) without running anything, and names the
# holder, so a hung holder fails loudly instead of blocking every lane. 75 is
# deliberately not a build failure: a lane that sees 75 has not tested
# anything and must not report a result.
#
# A killed build does not leave a stale green behind in either toolchain, both
# measured: a killed rustc gives cargo exit 101 and "(signal: 9, SIGKILL: kill)"
# in the log, and the next cargo test recompiles rather than reusing the old
# artifact; a killed flutter frontend server leaves the run stalled with no
# exit code at all. The one way to get a stale green is to run the artifact by
# hand, which is not a test result.

set -uo pipefail

LOCK="${BUILD_LOCK:-/tmp/reev-heavy-build.lock}"
HOLDER="$LOCK.holder"
WAIT="${BUILD_LOCK_TIMEOUT:-900}"

die() { printf 'build-lock: %s\n' "$1" >&2; exit 2; }

[[ "$#" -gt 0 ]] || die "usage: scripts/build-lock.sh <command> [args...]"
command -v flock >/dev/null 2>&1 || die "flock not found (util-linux); cannot serialise builds"

# Record who holds the lock, so a waiting lane can say what it is waiting for.
exec 9>"$LOCK" || die "cannot open lock file $LOCK"
if ! flock -w "$WAIT" 9; then
  if [[ -r "$HOLDER" ]]; then
    printf 'build-lock: waited %ss for %s, still held by: %s\n' \
      "$WAIT" "$LOCK" "$(cat "$HOLDER" 2>/dev/null)" >&2
  else
    printf 'build-lock: waited %ss for %s, holder unknown\n' "$WAIT" "$LOCK" >&2
  fi
  printf 'build-lock: nothing was run and nothing was tested. Not a build failure.\n' >&2
  exit 75
fi

printf '%s pid=%s started=%s cmd=%s\n' "$$" "$$" "$(date -Is)" "$*" > "$HOLDER"

# Keep the lock held for the whole child lifetime, and let the child's own exit
# code through unchanged.
"$@"
rc=$?

rm -f "$HOLDER" 2>/dev/null
exit "$rc"
