#!/usr/bin/env python3
"""The tests nobody runs.

Nineteen tests in this tree carry `#[ignore]`. They are excluded from the gate because they are
slow - about five minutes of test time in release, ten times that in debug - and until this file
existed every one of them was an assertion with no verdict: it compiled, it printed "ignored", and
nothing anywhere evaluated it.

The list is the source, not a log. `check` scans the tree for `#[ignore]` sites and requires every
one of them to be either run by the scheduled job or excluded here with a reason. A new ignore that
is neither fails the job before any test runs, which is the hole this file exists to close: the
gate's own ignored count is a count of what a default-feature debug build reports, and it missed
bench_20k entirely - in the source, out of the set, behind a feature nothing builds.

`list` prints the tests to run, one `crate|target|test` per line, so the shell loop and this check
cannot disagree about what the set is.

`durations` compares two runs and prints what changed. A change is reported, never failed on: a
bench job that goes red on a percentage is a bench job people learn to skip.
"""
import os
import re
import sys

# Run by the scheduled job: crate|target|test
RUN = [
    "reev-fts|cold_start|cold_start_100k",
    "reev-fts|cold_start|cold_start_1m",
    "reev-fts|cold_start|cold_start_recall_at_cap",
    "reev-fts|cold_start|compact_memory_1m",
    "reev-fts|cold_start|timing_breakdown_1m",
    "reev-fts|bench|insert_and_search_at_scale",
    "reev-fts|bench|snapshot_store_at_scale",
    "reev-fts|retrieve_bench|retrieval_vs_replay",
    "reev-fts|retrieve_bench|export_compression",
    "reev-fts|retrieve_bench|windowed_baseline_vs_history_context",
    "reev-snapshots|restore_bench|snapshot_restore_and_cold_open",
    "reev-snapshots|dedupe_bench|dedupe_on_edit_trace",
    "reev-agent-tools|bench_search|search_bench",
    "reev-agent-tools|bench_tools|tools_latency",
    "reev-agent-core|histctx_cost|history_hook_cost_on_vs_off",
    "reev-agent-core|leak_probe|leak_probe",
    "reev-agent-models|live_persistent|a_minute_long_tool_keeps_its_socket",
]

# Not run, and why. Each reason is a fact about the tree, not a preference.
EXCLUDED = [
    ("bench_20k",
     "the gix feature needs rustc 1.95 and the project pins 1.90.0, so gixb.rs compiles in no build "
     "this repository produces; the test cannot run until that is settled"),
    ("live_official_marketplaces_refresh",
     "calls the official marketplaces over the network; a red here would be about the runner, and a "
     "red that means nothing teaches people to ignore reds"),
]


def ignored_sites(root):
    """Every `#[ignore]` test in the tree, name -> file it lives in."""
    src = {}
    crates = os.path.join(root, "backend", "crates")
    for dirpath, _, files in os.walk(crates):
        for f in files:
            if not f.endswith(".rs"):
                continue
            p = os.path.join(dirpath, f)
            text = open(p, encoding="utf-8", errors="replace").read()
            for m in re.finditer(r"#\[ignore[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*fn\s+([A-Za-z0-9_]+)", text):
                src[m.group(1)] = os.path.relpath(p, root)
    return src


def check(root):
    src = ignored_sites(root)
    run = {line.split("|")[2].strip() for line in RUN}
    excluded = {name for name, _ in EXCLUDED}
    known = run | excluded

    missing = sorted(set(src) - known)
    stale = sorted(known - set(src))
    if missing:
        print("### UNACCOUNTED IGNORE: these tests carry #[ignore] and this job neither runs them "
              "nor names them excluded:")
        for t in missing:
            print(f"  {t}  ({src[t]})")
    if stale:
        print("### STALE ENTRY: this job names a test the tree no longer carries:")
        for t in stale:
            print(f"  {t}")
    if missing or stale:
        return 1
    print(f"ignored sites in the source: {len(src)} - run: {len(run)}, excluded with a reason: {len(excluded)}")
    for name, why in EXCLUDED:
        print(f"  excluded: {name} - {why}")
    return 0


def load(path):
    out = {}
    for line in open(path):
        parts = line.strip().split("|")
        if len(parts) == 5:
            out[parts[2]] = int(parts[3])
    return out


def durations(prev, cur):
    a, b = load(prev), load(cur)
    changed = False
    for name in sorted(b):
        if name in a and a[name] > 0:
            delta = b[name] - a[name]
            if abs(delta) >= max(2, a[name] // 2):
                changed = True
                print(f"CHANGED {name}: {a[name]}s -> {b[name]}s ({delta:+d}s)")
    if not changed:
        print("no test changed by more than half its previous duration")
    return 0


def main(argv):
    cmd = argv[1] if len(argv) > 1 else ""
    if cmd == "list":
        for line in RUN:
            print(line)
        return 0
    if cmd == "check":
        return check(argv[2] if len(argv) > 2 else ".")
    if cmd == "durations":
        return durations(argv[2], argv[3])
    print("usage: ignored_tests.py list | check [repo-root] | durations <prev> <cur>", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
