#!/usr/bin/env python3
"""Refuse a change that adds a credential.

Why this exists: on 2026-12-06 a scratch helper that held the gate token was sourced,
printed the token, and the value landed in a tool result. Nothing was committed that
night - the whole tree and every ref were scanned afterwards and came back clean - but
nothing in the pipeline would have stopped it if it had been, and the only reason it
was caught is that a person read the output. This is the stop.

What it scans: lines a change *adds*, never the tree. A tree scan is wrong twice over -
the repo already carries token-shaped strings on purpose (backend/crates/reev-agent-tools/
src/scrub.rs is the scrubber's own pattern list, and several tests carry AWS example keys),
so a tree scan reds on correct code, and a check that fires on correct code is a check
people learn to wave through. Added lines are the thing that can become a new leak.

Where it runs: tool/prepush_checks.sh before a push, and the linux-gates step "no
credential in what this change adds". Both run this file; there is one definition.

Output: `path:line:class`. The value is never printed, in any mode, including on failure -
a scanner that echoes what it found is the same bug one layer down.

What it does not look at: binary changes. This check reads added text lines, and a binary file
produces none, so a commit made only of images or archives scans zero lines. That is reported as
its own outcome and passes, because refusing it would red every master re-cut this repo makes -
but it is a limitation, not a clean bill: a keystore, a sqlite file or a zipped config can carry a
credential and this check will not see it. An empty diff, which has nothing to scan and no binary
to explain it, still fails.

Classes mirror backend/crates/reev-agent-tools/src/scrub.rs, so what this refuses to
commit is what the product already refuses to hand a model.
"""
import argparse
import re
import subprocess
import sys

# (class name, pattern). Keep in step with scrub.rs::patterns().
CLASSES = [
    ("pem-private-key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
    ("authorization-header", r"(?i)\b(?:authorization\s*[:=]\s*)(?:bearer|basic|token)\s+[A-Za-z0-9._~+/=\-]{8,}"),
    ("bearer-token", r"(?i)\bbearer\s+[A-Za-z0-9._~+/=\-]{16,}"),
    ("url-credentials", r"(?i)\b[a-z][a-z0-9+.\-]*://[^/\s:@${}]+:[^/\s@${}]+@"),
    ("openai-key", r"\bsk-[A-Za-z0-9_\-]{16,}\b"),
    ("github-token", r"\bgh[pousr]_[A-Za-z0-9]{20,}\b"),
    ("github-fine-grained", r"\bgithub_pat_[A-Za-z0-9_]{20,}\b"),
    ("slack-token", r"\bxox[abprs]-[A-Za-z0-9\-]{10,}\b"),
    ("aws-access-key", r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    ("google-api-key", r"\bAIza[0-9A-Za-z_\-]{30,}\b"),
    ("jwt", r"\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\b"),
    # The generic rule, deliberately narrower than scrub.rs's key=value rule: it wants a
    # secret-shaped name AND a value of 20+ run-together characters. scrub.rs can afford the
    # loose version because file-content tools skip it; a push guard cannot, because
    # `secret: 'hunter2'` in a test fixture is ordinary source and blocking it teaches lanes
    # to add opt-outs by habit.
    (
        "generic-secret",
        r"(?i)[A-Za-z0-9_.\-]*(?:api[_\-]?key|secret|token|passw(?:or)?d|passwd|credential|private[_\-]?key|access[_\-]?key)"
        r"[A-Za-z0-9_.\-]*\s*[:=]\s*(?:\"|')?(?=[A-Za-z0-9+/=\-]{20,})(?=[A-Za-z0-9+/=\-]*[0-9])[A-Za-z0-9+/=\-]{20,}",
    ),
]
COMPILED = [(name, re.compile(pat)) for name, pat in CLASSES]

# A line may opt out on purpose, with a reason, in the diff where a reader can see it.
ALLOW = re.compile(r"secret-scan:\s*allow\s+(\S.*)$")


def classify(line):
    """The first class this line matches, or None."""
    for name, rx in COMPILED:
        if rx.search(line):
            return name
    return None


def scan_added(rows):
    """rows: iterable of (path, lineno, text). Returns (findings, allowed, scanned)."""
    findings, allowed, scanned = [], 0, 0
    for path, lineno, text in rows:
        scanned += 1
        m = ALLOW.search(text)
        if m and m.group(1).strip():
            allowed += 1
            continue
        cls = classify(text)
        if cls:
            findings.append((path, lineno, cls))
    return findings, allowed, scanned


def added_lines(diff_text):
    """Yield (path, lineno, text) for every added line in a unified diff (-U0 or not)."""
    path, lineno = None, 0
    for line in diff_text.splitlines():
        if line.startswith("+++ "):
            p = line[4:].strip()
            path = None if p == "/dev/null" else (p[2:] if p.startswith("b/") else p)
            continue
        if line.startswith("--- "):
            continue
        if line.startswith("@@"):
            m = re.search(r"\+(\d+)(?:,\d+)?", line)
            lineno = int(m.group(1)) if m else 0
            continue
        if path is None:
            continue
        if line.startswith("+"):
            yield (path, lineno, line[1:])
            lineno += 1
        elif line.startswith(" "):
            lineno += 1


def git_diff(args):
    r = subprocess.run(["git", "diff", "--no-color", "--no-ext-diff", "--unified=0"] + args,
                       capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write("secret_scan: git diff failed: %s\n" % r.stderr.strip())
        return None
    return r.stdout


def binary_files(diff_text):
    """How many files the diff changes as binaries - they contribute no added text lines."""
    n = 0
    for line in diff_text.splitlines():
        if line.startswith("Binary files ") or line.startswith("GIT binary patch"):
            n += 1
    return n


def report(rows, where, binaries=0):
    findings, allowed, scanned = scan_added(rows)
    for path, lineno, cls in findings:
        print("%s:%d:%s" % (path, lineno, cls))
    print("secret_scan: %s - %d added line(s) scanned, %d allowed with a reason, %d finding(s)"
          % (where, scanned, allowed, len(findings)))
    if findings:
        print("A credential in an added line is refused. Take the value out, read it from")
        print("where it already lives at use time, and do not print it. If the line is a")
        print("fixture and the value cannot be real, say so on the line:")
        print("    <the line>  # secret-scan: allow test fixture, value is not a credential")
        return 1
    if scanned == 0:
        if binaries:
            print("0 added text lines; %d binary file(s) changed, which this check does not scan."
                  % binaries)
            print("Not a clean bill: a binary can carry a credential and this check reads text lines.")
            return 0
        print("Nothing was scanned, so this is not a pass: no added lines were found in")
        print("what is about to be committed.")
        return 1
    return 0


def self_test():
    """Fixtures for every class, plus the shapes that must pass. Built at runtime so this
    file carries no token-shaped literal of its own."""
    fake = "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8"
    cases = {
        "github-token": "TOK=ghp_%s" % fake,
        "github-fine-grained": "TOK=github_pat_%s" % ("11" + fake + fake[:6]),
        "openai-key": "K=sk-%s" % fake,
        "slack-token": "K=xoxb-%s" % fake,
        "aws-access-key": "K=AKIA%s" % "Q7R8S9T0U1V2W3X4",
        "google-api-key": "K=AIza%s" % fake,
        "jwt": "K=eyJ%s.eyJ%s.c2ln%s" % (fake[:12], fake[:12], fake[:12]),
        "bearer-token": "curl -H 'X-Trace: Bearer %s'" % fake,
        "url-credentials": "git clone " + "https://" + "user:" + fake + "@example.invalid/x.git",
        # built from pieces so this file carries no token-shaped literal of its own
        "pem-private-key": "-----BEGIN " + "RSA PRIVATE KEY-----",
        "generic-secret": 'client_secret = "%s"' % fake,
    }
    failures = []
    # 1. every class is caught, and the finding names the class but not the value
    for want, text in cases.items():
        got = classify(text)
        if got != want:
            failures.append("class %s: expected a hit, got %r" % (want, got))
        rows = [("f.txt", 7, text)]
        findings, _, _ = scan_added(rows)
        if not findings:
            failures.append("class %s: scan_added found nothing" % want)
        elif findings[0][2] != want:
            failures.append("class %s: scan_added reported %s" % (want, findings[0][2]))
    # 2. the shape that actually bit us: a diff whose added line is a shell command that
    #    echoes a token, not a bare token on a line of its own.
    #    The value here is inside a command that writes a header file, which is the shape the
    #    Dec 6 helper had: the token was not alone on a line, it was an argument to printf.
    echoed = "printf 'Authorization: Bearer ghp_%s\\n' > /tmp/hdr" % fake
    if classify(echoed) not in ("authorization-header", "github-token"):
        failures.append("the echoed-command shape is not caught")
    #    and the same command with the value in a variable is not a leak into the repo, so it
    #    must pass: a scanner cannot follow a variable, and pretending to would be noise.
    if classify('printf "Authorization: Bearer %s\\n" "$GATE_TOKEN" > /tmp/hdr'):
        failures.append("a variable reference was treated as a credential")
    # 3. ordinary source must pass: these are the false positives that would teach a lane
    #    to opt out by habit.
    clean = [
        "final token = widget.token;",
        "let max_output_tokens: Option<usize> = None;",
        "secret: 'hunter2',",
        "apiKey: k,",
        "token_count = 0;",
        "// a ghp_ token is 40 characters",
        "password = user_input_password_field.text",
        "await _store.write(key: 'authToken', value: token);",
    ]
    for text in clean:
        got = classify(text)
        if got:
            failures.append("false positive on %r -> %s" % (text, got))
    # 4. the opt-out needs a reason, and works with one
    if classify("K=ghp_%s  # secret-scan: allow" % fake) is None:
        failures.append("an opt-out with no reason was accepted")
    rows = [("f.txt", 1, "K=ghp_%s  # secret-scan: allow fixture, not a credential" % fake)]
    findings, allowed, _ = scan_added(rows)
    if findings or allowed != 1:
        failures.append("an opt-out with a reason did not count as allowed")
    # 5. line numbers come from the hunk header, not from the diff position
    diff = (
        "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n"
        "@@ -10,0 +11,2 @@\n+line eleven\n+K=ghp_%s\n" % fake
    )
    rows = list(added_lines(diff))
    if [(p, n) for p, n, _ in rows] != [("a.txt", 11), ("a.txt", 12)]:
        failures.append("added-line numbering is wrong: %r" % ([(p, n) for p, n, _ in rows],))
    findings, _, scanned = scan_added(rows)
    if scanned != 2 or len(findings) != 1 or findings[0][1] != 12:
        failures.append("the finding's line number is wrong: %r" % (findings,))
    # 6. a diff that adds nothing clean is its own outcome, not a pass
    empty = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n"
    if list(added_lines(empty)):
        failures.append("an empty diff produced added lines")
    # 7. a diff made only of binaries is its own outcome and a pass, and an empty diff is not
    bin_diff = (
        "diff --git a/x.png b/x.png\nindex 111..222 100644\n"
        "Binary files a/x.png and b/x.png differ\n"
        "diff --git a/y.png b/y.png\nindex 333..444 100644\n"
        "Binary files a/y.png and b/y.png differ\n"
    )
    if binary_files(bin_diff) != 2:
        failures.append("binary_files counted %d in a two-binary diff" % binary_files(bin_diff))
    buf = []
    old_out = sys.stdout
    try:
        sys.stdout = type("C", (), {"write": lambda _s, t: buf.append(t), "flush": lambda _s: None})()
        rc_bin = report(added_lines(bin_diff), "self-test binary", binary_files(bin_diff))
        rc_empty = report(added_lines(""), "self-test empty", 0)
    finally:
        sys.stdout = old_out
    text = "".join(buf)
    if rc_bin != 0:
        failures.append("a binary-only diff was refused (rc %d)" % rc_bin)
    if "2 binary file(s) changed, which this check does not scan" not in text:
        failures.append("the binary-only pass did not say what it did not look at")
    if rc_empty != 1:
        failures.append("an empty diff passed (rc %d), and it must not" % rc_empty)
    if "Nothing was scanned, so this is not a pass" not in text:
        failures.append("the empty diff did not print its own refusal")

    # 8. nothing printed by a finding may contain the value
    buf = []
    old = sys.stdout
    try:
        sys.stdout = type("C", (), {"write": lambda _s, t: buf.append(t), "flush": lambda _s: None})()
        report([("f.txt", 3, "K=ghp_%s" % fake)], "self-test")
    finally:
        sys.stdout = old
    out = "".join(buf)
    if fake in out or "ghp_" in out:
        failures.append("the report printed the value")
    if "f.txt:3:github-token" not in out:
        failures.append("the report did not name path:line:class")

    if failures:
        for f in failures:
            print("FAIL " + f)
        print("secret_scan self-test: %d failure(s)" % len(failures))
        return 1
    print("secret_scan self-test: %d classes, %d clean lines, the echoed-command shape, the "
          "opt-out with and without a reason, hunk line numbers, a binary-only diff that passes "
          "and says what it did not scan, an empty diff that still fails, and a report that "
          "prints no value - all as expected." % (len(cases), len(clean)))
    return 0


def main():
    ap = argparse.ArgumentParser(description="refuse a credential in added lines")
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--staged", action="store_true", help="scan the index against HEAD")
    g.add_argument("--range", metavar="A..B", help="scan the added lines between two refs")
    g.add_argument("--self-test", action="store_true", help="prove the classes and the parser")
    a = ap.parse_args()

    if a.self_test:
        return self_test()
    if a.range:
        diff = git_diff([a.range])
        if diff is None:
            return 1
        return report(added_lines(diff), "range %s" % a.range, binary_files(diff))
    # --staged is the default: what is about to be committed.
    diff = git_diff(["--cached"])
    if diff is None:
        return 1
    return report(added_lines(diff), "staged against HEAD", binary_files(diff))


if __name__ == "__main__":
    sys.exit(main())
