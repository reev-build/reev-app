#!/usr/bin/env bash
# Drives the launches and the scrolling; the app measures itself.
#
#   perf-measure.sh <apk> <real|demo> <outdir>
#
#   real: three cold starts (force-stop between each) and three warm resumes
#         (the process stays alive), so the two are never confused: a first
#         launch pays the ~90 MB rootfs asset copy and the extraction, a later
#         one does not.
#   demo: one cold start, then a scrolling pass over the screen the build opens
#         on. A still screen proves nothing about jank; a swipe loop is what
#         makes the list actually build and paint frames.
#
# The numbers come from two places the app writes itself:
#   <app files>/perf/perf.jsonl   launch marks, resume timings, frame windows
#   logcat tag REEVPERF           one line per hub boot step, ms since process start
# This script only reads them back. It interprets nothing, so a wrong number is
# never invented here.
set -euo pipefail

apk="${1:?usage: perf-measure.sh <apk> <real|demo> <outdir>}"
mode="${2:-real}"
out="${3:-perf-out}"
pkg=dev.reev.reev_app
act="$pkg/.MainActivity"
mkdir -p "$out"

adb wait-for-device
# Animations off: a transition animation is a frame source that is not the app.
adb shell settings put global window_animation_scale 0
adb shell settings put global transition_animation_scale 0
adb shell settings put global animator_duration_scale 0
adb shell settings put system screen_off_timeout 1800000

adb install -r -g "$apk" > "$out/install.txt" 2>&1 || adb install -g "$apk" > "$out/install.txt" 2>&1
grep -q "Success" "$out/install.txt" || { echo "INSTALL FAILED"; cat "$out/install.txt"; exit 1; }

# pull <label>: the app's own record plus the boot steps from logcat.
pull() {
  adb shell run-as "$pkg" cat files/perf/perf.jsonl > "$out/perf-$1.jsonl" 2>"$out/perf-$1.err" || true
  # REEV carries the engine's own boot line (REEV_BOOT_EXTRACT: ms and archive
  # bytes for the first-boot unpack, which runs on its own thread after the hub
  # listener binds, so it is not part of hub-ready and must be read separately).
  adb logcat -d -s REEVPERF:I REEV:I flutter:V > "$out/logcat-$1.txt" 2>/dev/null || true
  adb shell run-as "$pkg" cat files/rootfs-extract.json > "$out/rootfs-extract-$1.json" 2>/dev/null || true
}

if [ "$mode" = real ]; then
  for i in 1 2 3; do
    adb shell am force-stop "$pkg"
    sleep 3
    adb logcat -c
    adb shell am start -W -n "$act" > "$out/cold-$i.am-start.txt" 2>&1 || true
    # Long enough for a first launch that pays the rootfs copy; the app writes
    # its launch record as soon as the hub is ready or fails, so this is a
    # ceiling, not a wait.
    sleep 45
    pull "cold-$i"
    adb shell input keyevent KEYCODE_HOME
    sleep 3
  done
  for i in 1 2 3; do
    adb logcat -c
    adb shell am start -W -n "$act" > "$out/warm-$i.am-start.txt" 2>&1 || true
    sleep 10
    pull "warm-$i"
    adb shell input keyevent KEYCODE_HOME
    sleep 3
  done
else
  adb shell am force-stop "$pkg"
  sleep 3
  adb logcat -c
  adb shell am start -W -n "$act" > "$out/cold.am-start.txt" 2>&1 || true
  sleep 15
  adb exec-out screencap -p > "$out/screen-before-swipe.png" 2>/dev/null || true
  adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" > "$out/resumed.txt" 2>&1 || true
  for _ in $(seq 1 20); do adb shell input swipe 540 1800 540 600 120; sleep 0.3; done
  sleep 2
  for _ in $(seq 1 10); do adb shell input swipe 540 600 540 1800 120; sleep 0.3; done
  sleep 2
  adb exec-out screencap -p > "$out/screen.png" 2>/dev/null || true
  pull "screen"
fi

echo "=== am start -W (system-reported, includes process fork and engine init) ==="
for f in "$out"/*.am-start.txt; do
  [ -f "$f" ] || continue
  echo "--- $(basename "$f")"
  grep -E "Status|LaunchState|TotalTime|WaitTime|ThisTime" "$f" || true
done

echo "=== the app's own records ==="
for f in "$out"/perf-*.jsonl; do
  [ -f "$f" ] || continue
  echo "--- $(basename "$f") ($(wc -l < "$f") lines)"
  cat "$f"
done

echo "=== hub boot steps (ms since process start) ==="
for f in "$out"/logcat-*.txt; do
  [ -f "$f" ] || continue
  echo "--- $(basename "$f")"
  grep "REEVPERF" "$f" || true
done
