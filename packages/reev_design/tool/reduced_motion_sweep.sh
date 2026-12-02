#!/usr/bin/env bash
# Runs the full suite with platform disable-animations on. Exceptions from
# widgets under reduced motion fail the run; golden pixel mismatches caused by
# the changed timing are listed separately and must be reviewed by eye.
set -u
cd "$(dirname "$0")/.."
ls test/*_test.dart | REEV_REDUCE_MOTION=1 xargs flutter test --no-pub 2>&1 | tee /tmp/rm_sweep.log | grep -E "^\s*[0-9:]+ \+[0-9]+.*\[E\]|Some tests|All tests" | sort -u | tail -40
