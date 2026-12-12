#!/usr/bin/env python3
"""Self-test for check_i18n.py: the gate has to be red when its comparison breaks.

Why this exists. check_i18n.py ran for a week reporting errors=0 on a tree with a
broken placeholder declaration, because it compared the English text with the
Arabic text and never read the "placeholders" metadata. Commit 75820479 added the
comparison. This proves that comparison is still there and still fails: the
self-test runs the real checker over a known-bad ARB pair kept in this directory
and requires exit 1 with that exact failure, then over a known-good pair and
requires exit 0.

Two things it deliberately does not do.

It does not mutate the live catalog. A gate step that edits a real ARB and puts
it back is how a check becomes flaky and then gets a `|| true`; the fixtures are
committed files that nothing else reads.

It does not run the checker where the checker happens to be. check_i18n.py finds
its package from its own path and then walks two levels up for every ARB pair in
the tree, so running it from a directory that contains other checkouts reports
failures from trees that are not ours. This builds a throwaway repo, copies the
real checker and a minimal policy into it, and runs it there with an unrelated
cwd. The assertion that the failure count is exactly one is the guard against
that: a run that picks up anything else fails the self-test.
"""
import json, os, shutil, subprocess, sys, tempfile

here = os.path.dirname(os.path.abspath(__file__))
checker = os.path.join(here, "check_i18n.py")
fixtures = os.path.join(here, "selftest")

POLICY = {"requiredNamespaces": []}
ARB_PAIRS = ["packages/reev_l10n/lib/l10n"]

def build(tmp, fixture):
    """A throwaway repo holding only this package, so the tree walk sees one pair."""
    pkg = os.path.join(tmp, "repo", "packages", "reev_l10n")
    os.makedirs(os.path.join(pkg, "lib", "l10n"), exist_ok=True)
    os.makedirs(os.path.join(pkg, "tool"), exist_ok=True)
    shutil.copy(checker, os.path.join(pkg, "tool", "check_i18n.py"))
    for name, value in (("ci-policy.json", POLICY), ("ratchet.json", []), ("key-status.json", {}), ("arb-pairs.json", ARB_PAIRS)):
        with open(os.path.join(pkg, "tool", name), "w", encoding="utf-8") as fh:
            json.dump(value, fh, indent=1, ensure_ascii=False)
    for name in ("app_en.arb", "app_ar.arb"):
        shutil.copy(os.path.join(fixtures, fixture, name), os.path.join(pkg, "lib", "l10n", name))
    return os.path.join(pkg, "tool", "check_i18n.py")

def run(script, cwd):
    p = subprocess.run([sys.executable, script], cwd=cwd, capture_output=True, text=True)
    return p.returncode, p.stdout + p.stderr

def main():
    failures = []
    # cwd is deliberately somewhere unrelated: the checker must not depend on it.
    with tempfile.TemporaryDirectory() as outer:
        cwd = os.path.join(outer, "elsewhere")
        os.makedirs(cwd)

        with tempfile.TemporaryDirectory() as tmp:
            script = build(tmp, "known-bad")
            code, out = run(script, cwd)
        fails = [l for l in out.splitlines() if l.startswith("FAIL ")]
        want = "selftestPlaceholderDrift: placeholders declared ['number'] vs used ['size']"
        if code != 1:
            failures.append(f"known-bad fixture exited {code}, expected 1")
        if len(fails) != 1:
            failures.append(f"known-bad fixture produced {len(fails)} FAIL lines, expected exactly 1 "
                            f"(a run that picks up trees outside the fixture is not testing this gate): {fails[:3]}")
        if not any(want in f for f in fails):
            failures.append(f"known-bad fixture did not report the placeholder comparison; got {fails[:3]}")

        # An empty Arabic value for a key that has English text is a missing translation, not a
        # translation. This fixture is the failure that shipped: a blank string present in app_ar.arb,
        # counted as translated by every check that asked whether the key was there.
        with tempfile.TemporaryDirectory() as tmp:
            script = build(tmp, "empty-ar")
            code, out = run(script, cwd)
        fails = [l for l in out.splitlines() if l.startswith("FAIL ")]
        want_empty = "selftestEmptyArabic: empty Arabic for a key that has English - remove the entry and mark it pending-review"
        if code != 1:
            failures.append(f"empty-ar fixture exited {code}, expected 1")
        if not any(want_empty in f for f in fails):
            failures.append(f"empty-ar fixture did not report the empty-Arabic check; got {fails[:3]}")

        with tempfile.TemporaryDirectory() as tmp:
            script = build(tmp, "known-good")
            code, out = run(script, cwd)
        fails = [l for l in out.splitlines() if l.startswith("FAIL ")]
        if code != 0:
            failures.append(f"known-good fixture exited {code}, expected 0: {fails[:3]}")
        if fails:
            failures.append(f"known-good fixture produced FAIL lines: {fails[:3]}")

    if failures:
        print("CHECK_I18N SELFTEST FAILED: the placeholder comparison is not doing its job.")
        for f in failures:
            print("  " + f)
        print("  The check this guards: check_i18n.py must fail when an ARB message uses one")
        print("  argument and its @-metadata declares another. Commit 75820479 added it.")
        return 1
    print("check_i18n selftest: known-bad pair fails with the placeholder comparison named, "
          "known-good pair passes, exactly one failure in the bad run.")
    return 0

if __name__ == "__main__":
    sys.exit(main())
