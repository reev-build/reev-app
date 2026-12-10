#!/usr/bin/env bash
# Every guard the gate runs over a change, in one command, for a lane to run before it
# says a change is ready.
#
# Why this file exists: twice in one night a lane's local run was a strict subset of
# what linux-gates runs, and both times the missing piece was a script that reads the
# files the change touched. On 2026-12-09 a guard compiled none of lib/. On 2026-12-10
# a lane added a 21st settings section, ran the Flutter suites, check_i18n.py,
# reference_screens.py and the l10n regeneration, pushed, and linux-gates run
# 48443497600 reded "Screens covered end to end" on scripts/frontend_surfaces.py -
# because that script derives the visible-section count from the enum the change
# edited and compares it with a manifest. Nothing about that red was unclear. The
# script was simply on nobody's list, and "I did not know that script owned this
# count" is not a thing a lane can know unless the list is written down.
#
# So this is the list. It runs every python or shell check that linux-gates runs. It
# runs all of them even after one fails, and names the failures at the end, because
# the point is to see the whole set in one pass rather than to stop at the first.
#
# What it deliberately leaves out, and why - each of these needs something the gate
# builds or fetches first, so running it here would report the environment, not the
# change:
#   tool/failure_delta.py                      reads a suite's log; the gate runs it
#                                              after dart-packages/dart-app finish
#   scripts/check_shot.py                      reads emulator screenshots
#   scripts/fetch-rootfs.sh, stage-proot.sh    download a rootfs (network)
#   scripts/build-builtin-skills.mjs --check   needs node; generated-drift names it
#                                              as not wired in yet
# The Flutter suites and the cargo suites are not here either: a lane runs those
# directly, and every red one of them produces already names its file and test.
#
# Usage:
#   tool/prepush_checks.sh          # all checks, summary at the end
#   tool/prepush_checks.sh -q       # same, but only a failing check's output is shown
#
# Reference screens: scripts/reference_screens.py checks our side of every citation on
# every run, and the reference side only where REFERENCE_ROOT points at the pinned
# archive. Without it the check still passes and says so; set it to check both halves:
#   git clone --depth 1 https://github.com/zai-org/ZCode.git /tmp/refpin
#   REFERENCE_ROOT=/tmp/refpin tool/prepush_checks.sh
#
# Toolchain: the l10n check compares generated files byte for byte, and the delegate
# scaffolding moves between Flutter patch releases. The gate pins 3.50.2; this script
# prints the version it finds and warns when it is not that one.
set -uo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

quiet=0
for arg in "$@"; do
  case "$arg" in
    -q|--quiet) quiet=1 ;;
    -h|--help) sed -n '2,45p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $arg (try --help)" >&2; exit 2 ;;
  esac
done

if ! command -v python3 >/dev/null 2>&1; then
  echo "prepush: python3 is not on PATH, and every check here needs it" >&2
  exit 2
fi

pin=3.50.2
have=$(command -v flutter >/dev/null 2>&1 && flutter --version 2>/dev/null | head -1 | awk '{print $2}' || true)
echo "prepush: repo $root"

results=()
failed=()
now_ms() { date +%s%3N; }

# run_check <gate job that owns it> <name> <function>
run_check() {
  local job="$1" name="$2" fn="$3"
  local start end status out rc
  printf '\n===== %s   [gate job: %s]\n' "$name" "$job"
  start=$(now_ms)
  out=$(mktemp)
  ( set -o pipefail; "$fn" ) >"$out" 2>&1
  rc=$?
  end=$(now_ms)
  if [ $rc -eq 0 ]; then
    status=PASS
  else
    status=FAIL
    failed+=("$name (gate job: $job)")
  fi
  if [ "$status" = FAIL ] || [ $quiet -eq 0 ]; then
    sed 's/^/    /' "$out"
  fi
  rm -f "$out"
  results+=("$(printf '%-4s %6sms  %-32s %s' "$status" "$((end - start))" "$name" "gate job: $job")")
}

# --- the checks, in the order the gate's jobs run them -------------------------------

# A red, not a warning. The l10n comparison is byte-for-byte against generated files, and a
# different Flutter writes the localization delegates differently, so on any other SDK this
# script is not reproducing the gate's answer - it is reproducing this box's. A warning that
# says "this may be wrong" is read as "this is fine" at 3am, which is the whole reason the
# drift job pins 3.50.2 in the first place.
c_toolchain_pin() {
  if [ -z "$have" ]; then
    echo "TOOLCHAIN: flutter is not on PATH, and the gate pins $pin."
    echo "The l10n check cannot reproduce the gate's answer without it."
    return 1
  fi
  if [ "$have" != "$pin" ]; then
    echo "TOOLCHAIN: flutter $have, the gate pins $pin."
    echo "A different patch release writes the localization delegates differently, so the l10n"
    echo "comparison below answers for this SDK and not for the gate's. Put $pin on PATH:"
    echo "  git clone --depth 1 --branch $pin https://github.com/flutter/flutter.git /tmp/flutter"
    return 1
  fi
  echo "flutter $have, the version the gate pins."
}

c_i18n() { python3 packages/reev_l10n/tool/check_i18n.py; }
c_i18n_selftest() { python3 packages/reev_l10n/tool/check_i18n_selftest.py; }
c_skills_bundle() { python3 tool/skills_bundle_check.py; }

c_host_channels() {
  local committed=app/test/support/host_channels.dart out
  out=$(mktemp --suffix=.dart)
  trap 'rm -f "$out"' RETURN
  python3 app/tool/gen_host_channels.py . "$out" || return 1
  if [ ! -f "$committed" ]; then
    echo "HOST CHANNEL DRIFT: $committed is missing from the tree, and the generator produces one."
    return 1
  fi
  if ! diff -u "$committed" "$out"; then
    echo "HOST CHANNEL DRIFT: the committed table is not what the generator produces."
    echo "The diff above reads committed -> generated. Regenerate it in the same commit as the"
    echo "host change that moved it:"
    echo "  python3 app/tool/gen_host_channels.py . app/test/support/host_channels.dart"
    return 1
  fi
  echo "$committed matches what the generator produces."
}

c_tokens() { python3 packages/reev_design/tool/check_tokens.py .; }

# The same four-part regeneration and the same three comparisons the l10n-gen-drift job
# runs, with the same rule: a hunk whose every changed line names a localization delegate
# is generator scaffolding, which moves between Flutter patch releases, and no ARB
# message contains it. A hunk that mixes scaffolding with a message still fails.
c_l10n_drift() {
  local ignore='Global[A-Za-z]*Localizations' untracked drift bad=0 paths stamp wrote
  stamp=$(mktemp)
  tool/l10n_regen.sh || { rm -f "$stamp"; return 1; }

  # A generator that ran and a generator that did nothing both leave no diff, and only one
  # of them is an answer. Measured 2026-12-10: a stub flutter on PATH made every
  # `flutter gen-l10n` a no-op and this check passed on an unregenerated tree. gen-l10n
  # always rewrites its output, so if none of the three gen directories has a file newer
  # than the run started, the regeneration did not happen and the comparison below is
  # vacuous.
  wrote=$(find packages/reev_l10n/lib/gen packages/reev_l10n/dev/pseudo_pkg/lib/gen \
               packages/reev_screens/lib/gen -name '*.dart' -newer "$stamp" 2>/dev/null | head -1)
  rm -f "$stamp"
  if [ -z "$wrote" ]; then
    echo "L10N GEN DID NOT RUN: no file under the three gen directories was rewritten."
    echo "A no-op regeneration leaves no diff, so the comparison below would pass on a stale tree."
    echo "Check that flutter on PATH is a real SDK ($pin) that can run gen-l10n."
    return 1
  fi

  paths="packages/reev_l10n/lib/gen packages/reev_l10n/tool/untranslated.json"
  untracked=$(git ls-files --others --exclude-standard -- $paths)
  drift=$(git --no-pager diff --ignore-matching-lines="$ignore" -- $paths)
  if [ -n "$untracked" ] || [ -n "$drift" ]; then
    echo "L10N GEN DRIFT: $paths is not what the generator produces."
    [ -n "$untracked" ] && { echo "Files the generator adds that are not committed:"; echo "$untracked"; }
    [ -n "$drift" ] && { echo "Hunks that differ (scaffolding-only hunks are ignored):"; echo "$drift"; }
    bad=1
  fi

  untracked=$(git ls-files --others --exclude-standard -- packages/reev_l10n/dev/pseudo_pkg | grep -v 'pubspec.lock$' || true)
  drift=$(git --no-pager diff --ignore-matching-lines="$ignore" -- packages/reev_l10n/dev/pseudo_pkg)
  if [ -n "$untracked" ] || [ -n "$drift" ]; then
    echo "PSEUDO L10N DRIFT: the committed pseudo package is not what its generators produce."
    [ -n "$untracked" ] && { echo "Files a generator adds that are not committed:"; echo "$untracked"; }
    [ -n "$drift" ] && { echo "Hunks that differ (ARB drift is tool/pseudo.py, gen drift is gen-l10n):"; echo "$drift"; }
    bad=1
  fi

  untracked=$(git ls-files --others --exclude-standard -- packages/reev_screens/lib/gen)
  drift=$(git --no-pager diff --ignore-matching-lines="$ignore" -- packages/reev_screens/lib/gen)
  if [ -n "$untracked" ] || [ -n "$drift" ]; then
    echo "SCREENS L10N GEN DRIFT: packages/reev_screens/lib/gen is not what the generator produces."
    [ -n "$untracked" ] && { echo "Files the generator adds that are not committed:"; echo "$untracked"; }
    [ -n "$drift" ] && { echo "Hunks that differ (scaffolding-only hunks are ignored):"; echo "$drift"; }
    bad=1
  fi

  if [ $bad -eq 1 ]; then
    echo "Run tool/l10n_regen.sh on flutter $pin and commit the output."
    return 1
  fi
  echo "all four l10n parts match what the generators produce (scaffolding-only hunks aside)."
}

c_frontend_surfaces() { python3 scripts/frontend_surfaces.py; }

c_reference_screens() {
  if [ -z "${REFERENCE_ROOT:-}" ]; then
    echo "note: REFERENCE_ROOT is unset, so only our side of each citation is checked."
    echo "      Set it to the pinned archive to check both halves:"
    echo "        git clone --depth 1 https://github.com/zai-org/ZCode.git /tmp/refpin"
    echo "        REFERENCE_ROOT=/tmp/refpin tool/prepush_checks.sh"
  fi
  python3 scripts/reference_screens.py
}

c_apk_abis() { bash app/android/scripts/check_apk_abis_selftest.sh; }

# --- run them -----------------------------------------------------------------------

run_check every-job               toolchain_pin               c_toolchain_pin
run_check dart-packages            check_i18n                  c_i18n
run_check dart-packages            check_i18n_selftest         c_i18n_selftest
run_check builtin-skills-bundle    skills_bundle_check         c_skills_bundle
run_check generated-drift          host_channels_table         c_host_channels
run_check generated-drift          design_tokens               c_tokens
run_check l10n-gen-drift           l10n_regen_idempotence      c_l10n_drift
run_check frontend-coverage        frontend_surfaces           c_frontend_surfaces
run_check reference-screens        reference_screens           c_reference_screens
run_check android-aarch64          check_apk_abis_selftest     c_apk_abis

echo
echo "===== summary"
printf '%s\n' "${results[@]}"
echo
if [ ${#failed[@]} -eq 0 ]; then
  echo "all ${#results[@]} checks passed"
  exit 0
fi
echo "${#failed[@]} of ${#results[@]} checks failed:"
printf '  - %s\n' "${failed[@]}"
echo "Each of these is a gate job that would red on this tree. Fix the tree, not the check."
exit 1
