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
#   tool/prepush_checks.sh --only package_smoke    # one check, by name from the summary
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
only=""
while [ $# -gt 0 ]; do
  case "$1" in
    -q|--quiet) quiet=1 ;;
    --only) shift; only=${1:-} ;;
    --only=*) only=${1#--only=} ;;
    -h|--help) sed -n '2,45p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1 (try --help)" >&2; exit 2 ;;
  esac
  shift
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
  if [ -n "$only" ] && [ "$only" != "$name" ]; then return 0; fi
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

# --- docs-only ------------------------------------------------------------------------
# A change that touches nothing but prose runs every check except the package smoke, and
# says so on one line. The alternative - skipping it silently - makes "no package_smoke line
# in the output" mean two different things, and a skip that has to be inferred from an
# absence is the same failure as a check named after a verdict it does not give.
#
# Defined by exclusion rather than by inclusion: any file that is not *.md means a full run,
# and so does a *.md under a directory that holds code, so a new top-level directory defaults
# to running rather than to skipping.
changed_files() {
  local base
  base=$(git merge-base HEAD origin/batch-rb2 2>/dev/null || true)
  { [ -n "$base" ] && git diff --name-only "$base"...HEAD
    git status --porcelain | awk '{print $2}'
  } | sort -u
}

docs_only() {
  local files f
  files=$(changed_files)
  [ -n "$files" ] || return 1
  while IFS= read -r f; do
    case "$f" in
      *.md) ;;
      *) return 1 ;;
    esac
    case "$f" in
      lib/*|test/*|packages/*/lib/*|backend/*|tool/*) return 1 ;;
    esac
  done <<< "$files"
  return 0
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
# The placer's checker is not on the gate's list - linux-gates never runs it - but its
# self-test is here because a self-test that runs when a person remembers is a test that
# stops running. Two fixtures, no build, no network: the cost is nothing next to a checker
# that the next person to edit it can break in silence.
c_secret_scan() {
  # What is about to be committed, never the tree: the repo carries token-shaped strings on
  # purpose (the scrubber's own pattern list, its fixtures, a docs example), and a guard that
  # reds on correct code is a guard people learn to wave through.
  local base
  if ! git diff --cached --quiet; then
    python3 tool/secret_scan.py --staged
    return
  fi
  base=$(git merge-base HEAD origin/batch-rb2 2>/dev/null || true)
  if [ -z "$base" ]; then
    echo "nothing is staged and origin/batch-rb2 is not fetched, so there is no range to scan."
    echo "That is not a pass: fetch the branch this change will be pushed onto."
    return 1
  fi
  python3 tool/secret_scan.py --range "$base..HEAD"
}

c_verify_patch_selftest() { python3 scripts/verify_patch.py --self-test; }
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

# The packages the diff touches get their own Flutter suites run. This exists because three
# times in one night a lane's local run was a strict subset of the gate, and all three had the
# same shape: a check that lived in a package nobody's list named. A list of checks is
# maintained by hand; this one follows the change. The case that produced it: a new ARB key
# moved reev_l10n's multi-placeholder census, check_i18n.py read the catalogs and passed, and
# the package's own gen_in_sync tests red on the gate four minutes later.
#
# What it runs: every packages/<name> the diff names that has a pubspec.yaml and a test/
# directory, plus app/ when app/ is touched. It does not walk dependents - a change in
# reev_l10n does not re-run reev_settings through it, because that would make a one-key ARB
# edit run the whole tree.
#
# Budget: PREPUSH_PACKAGE_TEST_BUDGET seconds per package, default 110. A suite that does not
# finish inside it is reported as PARTIAL with the number of test files it started and never as
# a pass: the gate runs the whole suite, and a partial run's verdict is "not finished here".
#
# The check is called package_smoke, not package_suites, and the name is the whole interface.
# It was called package_suites and went green while no package finished: four packages at 110
# seconds each is 8m49s measured on 2026-12-10, and a full run is tens of minutes. A check
# whose name promises the suites and whose exit code means "the first 110 seconds of each
# compiled" is the light that is on and does not mean what its name says - the same shape as a
# golden comparator with a default tolerance. What it is actually worth is real and does not
# depend on finishing: a broken import or a compile error is caught here, before it costs a CI
# cycle. The budget is not raised to make it finish, because prepush that takes tens of
# minutes is prepush people skip with --no-verify. The gate holds the verdict; this holds the
# fast signal.
c_package_tests() {
  local base diff pkgs pkg out rc start end budget started ran failed=0 partial=0
  budget=${PREPUSH_PACKAGE_TEST_BUDGET:-110}
  base=$(git merge-base HEAD origin/batch-rb2 2>/dev/null || true)
  diff=$(
    { [ -n "$base" ] && git diff --name-only "$base"...HEAD
      git status --porcelain | awk '{print $2}'
    } | sort -u
  )
  if [ -z "$diff" ]; then
    echo "no changed files against ${base:-nothing}, so no package suite is named"
    return 0
  fi
  pkgs=$(printf '%s\n' "$diff" | sed -n 's#^\(packages/[^/]*\)/.*#\1#p' | sort -u)
  case "$diff" in *app/*) pkgs=$(printf '%s\napp\n%s' "$pkgs" | sort -u) ;; esac
  if [ -z "$pkgs" ]; then
    echo "the diff names no package (changed: $(printf '%s ' $diff | cut -c1-200)), so no suite is named"
    return 0
  fi
  for pkg in $pkgs; do
    if [ ! -f "$pkg/pubspec.yaml" ] || [ ! -d "$pkg/test" ]; then
      echo "== $pkg: no pubspec.yaml or no test/ directory, skipped"
      continue
    fi
    echo "== $pkg (budget ${budget}s)"
    out=$(mktemp)
    start=$(date +%s)
    ( cd "$pkg" && timeout "$budget" flutter test --concurrency=2 ) >"$out" 2>&1
    rc=$?
    end=$(date +%s)
    started=$(grep -c '^0[0-9]:[0-9][0-9] +' "$out" || true)
    ran=$(grep -oE '\+[0-9]+' "$out" | tail -1 | tr -d '+' || true)
    if [ $rc -eq 0 ]; then
      echo "   PASS $pkg: ${ran:-0} tests, $((end - start))s"
    elif [ $rc -eq 124 ]; then
      partial=$((partial + 1))
      echo "   PARTIAL $pkg: did not finish in ${budget}s, ${ran:-0} tests done so far."
      echo "   The gate runs the whole suite; this run's verdict is \"not finished here\", never a pass."
      echo "   Raise PREPUSH_PACKAGE_TEST_BUDGET if this package is the change's own."
      tail -3 "$out" | sed 's/^/     /'
    else
      failed=$((failed + 1))
      echo "   FAIL $pkg: ${ran:-0} tests ran before the failure, $((end - start))s"
      grep -E '^(❌|.*\[E\])|Expected:|Actual:|^  [a-z].*\(failed\)' "$out" | head -20 | sed 's/^/     /'
      grep -oE '[0-9]+ tests? passed, [0-9]+ failed' "$out" | tail -1 | sed 's/^/     /'
    fi
    rm -f "$out"
  done
  if [ $failed -gt 0 ]; then
    echo "$failed package suite(s) failed. The gate runs these too; fix the tree."
    return 1
  fi
  if [ $partial -gt 0 ]; then
    echo "$partial package suite(s) hit the ${budget}s budget and did not finish: their verdicts are"
    echo "unfinished, not green. Say which ones in the report and let the gate finish them."
  fi
  return 0
}

# --- run them -----------------------------------------------------------------------

run_check every-job               toolchain_pin               c_toolchain_pin
run_check dart-packages            check_i18n                  c_i18n
run_check dart-packages            check_i18n_selftest         c_i18n_selftest
run_check changes                 secret_scan                 c_secret_scan
run_check every-job               verify_patch_selftest       c_verify_patch_selftest
run_check builtin-skills-bundle    skills_bundle_check         c_skills_bundle
run_check generated-drift          host_channels_table         c_host_channels
run_check generated-drift          design_tokens               c_tokens
run_check l10n-gen-drift           l10n_regen_idempotence      c_l10n_drift
run_check frontend-coverage        frontend_surfaces           c_frontend_surfaces
run_check reference-screens        reference_screens           c_reference_screens
run_check android-aarch64          check_apk_abis_selftest     c_apk_abis
# Last, because it is the only one that compiles anything and the static answers are cheap.
if docs_only; then
  echo "docs-only: suites skipped, the gate runs the full set"
else
  run_check dart-packages/dart-app   package_smoke               c_package_tests
fi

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
