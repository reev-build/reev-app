#!/usr/bin/env python3
"""Check a patch against the real tree before it is allowed to land.

RUN THIS COPY, NOT YOUR OWN. A lane with a private copy of this file is running
whatever that copy said on the day it was taken, and the checks below have been
fixed several times; four false refusals in one night came from four copies at
four different ages. If this copy and the tip disagree, the tip is the one that
is right - check with:

    git rev-parse HEAD:scripts/verify_patch.py
    git hash-object scripts/verify_patch.py

The script says so itself when it can: see check_self_age() below.

Four checks, in this order. Each one exists because a patch got past the one
before it:

1. Skeleton placeholders. A patch cut against a skeleton tree can carry the
   skeleton's own stand-in lines ("// (unseen 1234)") inside hunk context. Those
   lines look like real code to the lane that cut it and like garbage to the
   real tree, so two hunks fail to apply and nobody notices until a user finds
   the missing feature. The patch is refused here, with the line numbers and the
   marker only, never the line itself.

2. The declared file set. A patch has to say which files it touches, in a
   `Declared-Files:` block in its preamble or in a `<patch>.files` sidecar. That
   set is compared with the diff headers, so a patch cannot quietly carry a
   fifth file the reviewer never looked at.

3. Binary files. An image or any other byte-carrying file has to travel in a
   `GIT binary patch` section. A text hunk for a .png applies cleanly and writes
   text where the image goes, so the file lands looking like an image and
   comparing as garbage: placement passes, every other check here passes, and
   the defect only appears on the next golden run. `Binary files a/x and b/x
   differ` is refused for the same reason - it names the change and carries none
   of it.

4. The real tree. `git apply --check` must pass under exactly one path root: our
   diffs arrive rooted at the repo root (a/app/lib/...) or at backend/
   (a/crates/reev-agent-models/...). Then every hunk's pre-image (its context and
   removed lines) must appear verbatim and contiguously in the target file. When
   it does not, this says which hunk and how far the pre-image matched, which is
   the cheaper read than a raw "does not apply".

THE PATCH SHAPE, in one place: scripts/patch-shape.md

Every patch carries this preamble, above the first diff header:

    From <40-hex> Mon Sep 17 00:00:00 2001
    From: <author name> <author email>
    Subject: <one line, no block header, no trailing colon>

    Base-Commit: <the upstream sha this was cut against>
    Declared-Files: <one path per line, or comma-separated>
    Note: <what the patch does, one line>

A preamble ABOVE the From line makes git am take the From line as the subject, so
the commit message lands as junk; the From line comes first, always.

A lane cannot fetch the base and therefore cannot cut against it. The one command
that puts the real base in a shallow clone, run before cutting:

    git fetch --depth=200 origin <base-sha> && git checkout -q FETCH_HEAD

Then cut, and declare that sha as Base-Commit. A patch cut from a lane's own
working copy declares a sha nobody else has, which this tool reports as
"not a commit in this clone".

Usage: verify_patch.py PATCH [PATCH...]
Exit: 0 every patch passed, 1 any patch failed.
"""

import contextlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

PLACEHOLDER = re.compile(r"\(\s*unseen\b", re.IGNORECASE)
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
DECLARED = re.compile(r"^Declared-Files(?:\s*\((\d+)\))?:\s*(.*)$", re.IGNORECASE)
DECLARED_COUNT = re.compile(r"^Declared-Files\s*\((\d+)\)\s*:", re.IGNORECASE)
# The sha, then anything: a lane that writes "Base-Commit: abc1234 (cut at the tip)"
# has declared its base, and an anchored match called that a missing declaration.
BASE = re.compile(r"^Base-Commit:\s*([0-9a-f]{7,40})\b", re.IGNORECASE)
# A create-only patch has no pre-image to place, so both path roots fit and the
# context cannot choose. Rather than make the lane add an unrelated line to the
# tree to disambiguate, the patch may say which root it was cut against.
PATCH_ROOT = re.compile(r"^Patch-Root:\s*(\S+)", re.IGNORECASE)
ROOT_ALIASES = {
    "repo": "repo root", "root": "repo root", "repo-root": "repo root", "": "repo root",
    "backend": "backend/", "backend/": "backend/",
}
ROOTS = [("repo root", []), ("backend/", ["-p1", "--directory=backend"])]


def read_lines(path):
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        return strip_mbox_signature(f.read().splitlines())


def strip_mbox_signature(lines):
    """Drop git format-patch's trailing signature block, if the patch has one.

    format-patch ends every patch with the mbox trailer: a line `-- ` and the
    version that cut it. Inside a hunk that line reads as a removed line, so the
    last hunk looks one old-side line longer than its header declares and a patch
    that applies perfectly is refused as miscounted - "declares -6 +14 but emits
    7 old-side and 14 new-side lines". The trailer is not part of the diff, so it
    goes before anything counts lines.

    Only the last three non-blank lines are considered, and only when what
    follows the `-- ` line looks like a version stamp, so a hunk whose final
    removed line happens to be `-- ` is not mistaken for a signature.
    """
    # A bare `--` cannot be a diff line: a removed line of content "-- " arrives
    # as "--- " and an added one as "+-- ", so the only line that is exactly
    # `--` after rstrip is the mbox trailer. It is cut wherever it sits in the
    # last stretch of the patch, whatever follows it - a lane that adds its own
    # footer under the trailer was getting the trailer counted as a removed line,
    # and then told its last hunk was miscounted.
    end = len(lines)
    for i in range(end - 1, max(end - 12, -1), -1):
        if lines[i].rstrip() == "--":
            return lines[:i]
    return lines


def check_self_age():
    """Say so when this copy is not the tip's copy.

    Silent when the two agree, when git is unavailable, or when the file is not
    tracked - a warning that fires on every run in a scratch tree would be noise,
    and noise is how a real warning gets skimmed.
    """
    try:
        here = os.path.dirname(os.path.abspath(__file__))
        rel = os.path.relpath(os.path.abspath(__file__), repo_root())
        mine = subprocess.run(["git", "hash-object", os.path.abspath(__file__)],
                              cwd=here, capture_output=True, text=True)
        tip = subprocess.run(["git", "rev-parse", "HEAD:" + rel.replace(os.sep, "/")],
                             cwd=here, capture_output=True, text=True)
        if mine.returncode or tip.returncode:
            return
        if mine.stdout.strip() and tip.stdout.strip() and mine.stdout.strip() != tip.stdout.strip():
            print(f"NOTE: this verify_patch.py is not the tip's copy "
                  f"(mine {mine.stdout.strip()[:10]}, tip {tip.stdout.strip()[:10]}). "
                  "The tip is the one that is right; a stale copy keeps reporting "
                  "bugs that were fixed.")
    except Exception:
        return


def placeholders(lines):
    """Patch line numbers whose hunk lines carry a skeleton placeholder."""
    hits = []
    for n, line in enumerate(lines, 1):
        if line.startswith(("diff --git", "@@", "---", "+++")):
            continue
        if line[:1] in (" ", "+", "-") and PLACEHOLDER.search(line):
            hits.append(n)
    return hits


TRAILER_KEYS = ("Base-Commit:", "Row:", "Declared-Files:")


def trailer_position(lines):
    """Trailer keys that sit below the `---` separator, as (line number, key).

    `git am` keeps the commit message above that line and discards everything
    under it. A block placed below it is therefore read by every check in this
    file - the text is right there - while the commit the patch produces carries
    none of it. That is not hypothetical: on 2026-12-10 four patches were cut
    with the block under the separator, this checker passed all four, and the
    commits landed with no Base-Commit, no Row and no Declared-Files. The placer
    restored the block by hand and said so in each body.

    Read only above the first diff header: `---` also begins every hunk's
    old-side file line, and only a line that is exactly `---` is the separator.
    """
    sep = None
    hits = []
    for n, line in enumerate(lines, 1):
        if line.startswith("diff --git"):
            break
        if sep is None:
            if line.rstrip() == "---":
                sep = n
            continue
        for key in TRAILER_KEYS:
            if line.startswith(key):
                hits.append((n, key.rstrip(":")))
    return hits


def declared_files(path, lines):
    """The files the patch says it touches, or None when it says nothing."""
    names = []
    preamble = []
    for line in lines:
        if line.startswith("diff --git"):
            break
        preamble.append(line)
    collecting = False
    for line in preamble:
        m = DECLARED.match(line.strip())
        if m:
            collecting = True
            # A block may be inline ("Declared-Files: a b") or comma-separated; the
            # cross-check against the diff's own targets catches a path with a space.
            names += [p.strip() for p in re.split(r"[,\s]+", m.group(2)) if p.strip()]
            continue
        if collecting:
            if not line.strip():
                collecting = False
                continue
            # A block that reaches the end of a commit message meets git's diffstat
            # ("3 files changed, 12 insertions(+)" and " path | 4 +-"). Those are not
            # declared files, and reading them as such is the trap that cost a lane
            # three attempts because git strips the trailing blank line that used to
            # end the block. The trap fails loudly, not quietly: a block cut short
            # leaves files touched but undeclared, and the cross-check below refuses
            # with their names, so the worst case is a refusal and never a pass.
            stripped = line.strip()
            if (re.match(r"^\s*\d+ files? changed", stripped)
                    or re.match(r"^\s*\S+ \| \d+", stripped)
                    or stripped == "---"          # format-patch's separator
                    or stripped.startswith("-- ")  # a signature separator
                    or stripped.startswith("diff --git")):
                collecting = False
                continue
            if re.match(r"^[A-Za-z][A-Za-z0-9-]*:", line.strip()):
                # Another preamble header (Base-Commit: and friends) ends the block.
                collecting = False
                continue
            names.append(line.strip())
    sidecar = path + ".files"
    if os.path.isfile(sidecar):
        with open(sidecar, "r", encoding="utf-8", errors="replace") as f:
            names += [l.strip() for l in f if l.strip() and not l.startswith("#")]
    names = [n for n in names if n]
    return names or None


def declared_count(lines):
    """The number the preamble claims, when it writes "Declared-Files (18):".

    A count in the header is a claim, so it is checked against the block rather
    than ignored: the automations cut at f2629b6a writes "Declared-Files (18):",
    and a lane that states a number invites someone to trust it.
    """
    for line in lines:
        if line.startswith("diff --git"):
            break
        m = DECLARED_COUNT.match(line.strip())
        if m:
            return int(m.group(1))
    return None


def base_commit(path, lines):
    """The commit the patch says it was cut against, or None when it says nothing."""
    for line in lines:
        if line.startswith("diff --git"):
            break
        m = BASE.match(line.strip())
        if m:
            return m.group(1)
    sidecar = path + ".base"
    if os.path.isfile(sidecar):
        with open(sidecar, "r", encoding="utf-8", errors="replace") as f:
            for line in f:
                v = line.strip()
                if not v or v.startswith("#"):
                    continue
                m = BASE.match(v)
                return m.group(1) if m else v
    return None


def declared_root(path, lines):
    """The path root the patch says it was cut against, as a ROOTS label, or None."""
    for line in lines:
        if line.startswith("diff --git"):
            break
        m = PATCH_ROOT.match(line.strip())
        if m:
            raw = m.group(1).strip().lower()
            return ROOT_ALIASES.get(raw, raw)
    sidecar = path + ".root"
    if os.path.isfile(sidecar):
        with open(sidecar, "r", encoding="utf-8", errors="replace") as f:
            raw = f.read().strip().lower()
            if raw:
                return ROOT_ALIASES.get(raw, raw)
    return None


def tree_label():
    """The tree this check read, so a verdict cannot be mistaken for one from another head.

    A chain read against a later tree reports PARTIALLY APPLIED, and the words look like a
    finding while the numbers look like evidence. Naming the tree is what lets a reader tell
    "this patch is half in the tree" from "I read it three commits too late".
    """
    head = head_sha()
    if not head:
        return "a tree with no resolvable HEAD"
    r = subprocess.run(["git", "rev-parse", "--abbrev-ref", "HEAD"], capture_output=True, text=True)
    branch = r.stdout.strip() if r.returncode == 0 else ""
    where = os.getcwd()
    return (f"{head[:7]} on {branch} at {where}" if branch and branch != "HEAD"
            else f"{head[:7]} (detached) at {where}")


def head_sha():
    r = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else ""


def resolve_commit(sha):
    r = subprocess.run(["git", "rev-parse", "--verify", "--quiet", sha + "^{commit}"],
                       capture_output=True, text=True)
    return r.stdout.strip() if r.returncode == 0 else None


def files_changed_between(old, new):
    """The paths that differ between two commits, or None when git cannot say."""
    r = subprocess.run(["git", "diff", "--name-only", old, new],
                       capture_output=True, text=True)
    if r.returncode != 0:
        return None
    return {l.strip() for l in r.stdout.splitlines() if l.strip()}


def commit_count_between(old, new):
    """How many commits sit between two revisions, or None when git cannot say."""
    r = subprocess.run(["git", "rev-list", "--count", f"{old}..{new}"],
                       capture_output=True, text=True)
    if r.returncode != 0:
        return None
    try:
        return int(r.stdout.strip())
    except ValueError:
        return None


def already_applied_state(lines):
    """How many of the patch's hunks already have their post-image in the tree.

    A patch that has landed and a patch whose files moved under it look the same to
    a base comparison, and they are not the same event: the first is a no-op to
    place, the second is a re-cut. The distinguishing question is whether the
    RESULT of each hunk is already there, so it is asked first and it is asked of
    every hunk, because a half-applied patch is the dangerous case - that is how one
    file ends up carrying two versions of one function.

    Returns (present, absent, present_files) where present_files is the set of paths
    whose hunks are all present.
    """
    per_file = hunks_by_file(lines)
    best = None
    for _label, root_extra in ROOTS:
        present, absent, done_files = 0, 0, set()
        for patch_file, file_hunks in per_file.items():
            file_all = True
            for line_no, old_start, block, is_new in file_hunks:
                target = target_path(patch_file, root_extra)
                added = added_lines(lines, line_no)
                removed = removed_lines(lines, line_no)
                if is_new:
                    # A file-creating hunk's post-image is the file existing WITH
                    # those contents. A file at that path whose contents differ is a
                    # conflict to look at, not an already-applied patch, and its
                    # pre-image block is empty by construction so the "no block"
                    # shortcut cannot be used here.
                    if not os.path.isfile(target):
                        here = False
                    elif added:
                        here = read_lines(target)[:len(added)] == added
                    else:
                        here = True
                elif not os.path.isfile(target):
                    here = False
                elif added:
                    have = read_lines(target)
                    post = post_image_lines(lines, line_no) or added
                    here = any(have[i:i + len(post)] == post
                               for i in range(len(have) - len(post) + 1))
                elif removed:
                    # A deletion's post-image is the absence of what it removes. A
                    # patch that only deletes has no added lines to look for, and
                    # asking for them would call a landed deletion "not applied".
                    #
                    # Each contiguous run is asked about SEPARATELY. One -U3 hunk can
                    # carry two deletions with context between them, and joining them
                    # into one block makes the block impossible to find in any file -
                    # so an unapplied patch was reported ALREADY APPLIED, which is the
                    # one verdict a lane acts on without checking.
                    have = read_lines(target)
                    runs = removed_runs(lines, line_no) or [removed]
                    here = all(
                        not any(have[i:i + len(run)] == run
                                for i in range(len(have) - len(run) + 1))
                        for run in runs
                    )
                else:
                    here = False
                if here:
                    present += 1
                else:
                    absent += 1
                    file_all = False
            if file_all and file_hunks:
                done_files.add(patch_file)
        if best is None or present > best[0]:
            best = (present, absent, done_files)
    return best


def commit_that_touched(paths):
    """The most recent commit touching any of these paths, as a short sha."""
    if not paths:
        return None
    r = subprocess.run(["git", "log", "-1", "--format=%h %s", "--"] + sorted(paths),
                       capture_output=True, text=True)
    return r.stdout.strip() or None


ALREADY_APPLIED = set()


def patch_key(path):
    """A diff path in one spelling: no ./ , no a/ or b/, no backend/ root."""
    p = path.replace("\\", "/")
    while p.startswith("./"):
        p = p[2:]
    if p.startswith("a/") or p.startswith("b/"):
        p = p[2:]
    if p.startswith("backend/"):
        p = p[len("backend/"):]
    return p


def diff_files(lines):
    """The paths in the patch's diff headers, without the a/ b/ prefixes.

    Most lane patches are cut by hand and carry no `diff --git` line at all -
    they open with `--- a/path` and `+++ b/path`. Both shapes have to be read,
    or the guard simply says "no diff headers" and checks nothing.
    """
    out = []
    for line in lines:
        if line.startswith("diff --git "):
            parts = line.split()
            if len(parts) == 4:
                out.append(parts[3][2:])
    if out:
        return out
    for line in lines:
        if line.startswith("+++ b/"):
            out.append(line[len("+++ b/"):].strip())
    return out


def hunks_by_file(lines):
    """{diff-header path: [(patch_line_number, old_start, pre_image_lines, is_new)]}.

    Hunks belong to the file above them: a patch with two files must not have its
    second file's context checked against the first file's hunks.
    """
    out = {}
    cur_file = None
    cur = None
    is_new = False
    for n, line in enumerate(lines, 1):
        if line.startswith("diff --git "):
            if cur and cur_file:
                out.setdefault(cur_file, []).append(cur)
            cur = None
            parts = line.split()
            cur_file = parts[3][2:] if len(parts) == 4 else None
            is_new = False
            continue
        if line.startswith("new file mode"):
            is_new = True
            continue
        if line.strip() == "--- /dev/null":
            is_new = True
            continue
        if line.startswith("--- a/"):
            # A hand-cut patch has no `diff --git`: this line opens the file.
            if cur and cur_file:
                out.setdefault(cur_file, []).append(cur)
            cur = None
            cur_file = line[len("--- a/"):].strip()
            is_new = False
            continue
        if line.startswith("+++ b/"):
            if not cur_file:
                cur_file = line[len("+++ b/"):].strip()
            continue
        m = HUNK.match(line)
        if m:
            if cur and cur_file:
                out.setdefault(cur_file, []).append(cur)
            cur = (n, int(m.group(1)), [], is_new)
            continue
        if cur is None:
            continue
        if line[:1] in (" ", "-"):
            cur[2].append(line[1:])
        elif line[:1] == "+" or line.startswith("\\"):
            continue
        else:
            out.setdefault(cur_file, []).append(cur)
            cur = None
    if cur and cur_file:
        out.setdefault(cur_file, []).append(cur)
    return out


def hunk_counts(lines):
    """Hunks whose declared counts do not match the lines they emit.

    A wrong count makes the applier read past the end of the hunk - into the
    next file's header, or the end of the patch - and then search every file for
    a block that was never in one. Both `git apply` and `patch` then say only
    "does not apply", pointing at a file whose context is perfectly fine.

    Returns [(patch_line_no, path, old_declared, old_emitted, new_declared,
    new_emitted)].
    """
    out = []
    cur_file = None
    cur = None

    def close():
        if cur is None:
            return
        line_no, od, nd, oseen, nseen = cur
        if (od, nd) != (oseen, nseen):
            out.append((line_no, cur_file, od, oseen, nd, nseen))

    for n, line in enumerate(lines, 1):
        if line.rstrip() == "--":
            # the mbox trailer, if one survived the strip: it is not a removed line
            close()
            cur = None
            break
        if line.startswith("diff --git "):
            close()
            cur = None
            parts = line.split()
            cur_file = parts[3][2:] if len(parts) == 4 else None
            continue
        if line.startswith("--- a/"):
            close()
            cur = None
            cur_file = line[len("--- a/"):].strip()
            continue
        if line.startswith("+++ b/"):
            if not cur_file:
                cur_file = line[len("+++ b/"):].strip()
            continue
        m = HUNK.match(line)
        if m:
            close()
            od = int(m.group(2)) if m.group(2) is not None else 1
            nd = int(m.group(4)) if m.group(4) is not None else 1
            cur = [n, od, nd, 0, 0]
            continue
        if cur is None:
            continue
        c = line[:1]
        if c == " ":
            cur[3] += 1
            cur[4] += 1
        elif c == "-":
            cur[3] += 1
        elif c == "+":
            cur[4] += 1
        elif line.startswith("\\"):
            continue
        else:
            close()
            cur = None
    close()
    return out


def added_tail_hunks(lines):
    """The last hunk of each file, when it ends on an added line.

    git apply cannot anchor the end of a hunk that finishes on a `+` line: it
    refuses the patch even though every pre-image line is in the tree verbatim,
    and the same hunk applies the moment one real line is appended as trailing
    context. GNU patch refuses some of these too. Measured on three lane patches
    tonight and on the two controls in the self-test, so it is checked here
    rather than left to the applier's error message.

    Returns [(patch_line_no, path, old_start, pre_image_lines)].
    """
    per_file = {}
    cur_file = None
    cur = None
    for n, line in enumerate(lines, 1):
        if line.startswith("diff --git "):
            if cur and cur_file:
                per_file[cur_file] = cur
            parts = line.split()
            cur_file = parts[3][2:] if len(parts) == 4 else None
            cur = None
            continue
        if line.startswith("--- a/"):
            if cur and cur_file:
                per_file[cur_file] = cur
            cur = None
            cur_file = line[len("--- a/"):].strip()
            continue
        if line.startswith("+++ b/"):
            if not cur_file:
                cur_file = line[len("+++ b/"):].strip()
            continue
        m = HUNK.match(line)
        if m:
            cur = {"line_no": n, "old_start": int(m.group(1)), "pre": [], "last": ""}
            continue
        if cur is None:
            continue
        c = line[:1]
        if c == " ":
            cur["pre"].append(line[1:])
            cur["last"] = " "
        elif c == "-":
            cur["pre"].append(line[1:])
            cur["last"] = "-"
        elif c == "+":
            cur["last"] = "+"
        elif line.startswith("\\"):
            continue
        else:
            if cur_file:
                per_file[cur_file] = cur
            cur = None
    if cur and cur_file:
        per_file[cur_file] = cur
    return [(v["line_no"], f, v["old_start"], v["pre"])
            for f, v in per_file.items() if v["last"] == "+" and v["pre"]]


def applies(path, extra):
    r = subprocess.run(["git", "apply", "--check"] + extra + [path],
                       capture_output=True, text=True)
    return r.returncode == 0, (r.stderr or r.stdout).strip()


def target_path(patch_file, root_extra):
    """Where a diff-header path lands in the checkout for a given root."""
    if root_extra:
        return os.path.join("backend", patch_file)
    return patch_file


def pre_image_at_base(base, patch_file, block, root_extra):
    """Where the pre-image sits in the file as of the patch's declared base, if anywhere."""
    if not base or not block:
        return None
    target = target_path(patch_file, root_extra).replace(os.sep, "/")
    r = subprocess.run(["git", "show", f"{base}:{target}"], capture_output=True, text=True)
    if r.returncode != 0:
        return None
    have = r.stdout.splitlines()
    n = len(block)
    for i in range(0, len(have) - n + 1):
        if have[i:i + n] == block:
            return i + 1
    return None


def check_pre_image(patch_file, block, old_start, root_extra):
    """Where the pre-image block really sits in the file, if anywhere."""
    target = target_path(patch_file, root_extra)
    if not os.path.isfile(target):
        return ("missing-file", None, 0)
    have = read_lines(target)
    n = len(block)
    if not n:
        return ("empty", None, 0)

    def at(i):
        return have[i:i + n] == block

    if 1 <= old_start and at(old_start - 1):
        return ("exact", old_start, n)
    for i in range(0, len(have) - n + 1):
        if at(i):
            return ("drift", i + 1, n)
    # how far the block matches where the patch says it starts
    matched = 0
    i = max(old_start - 1, 0)
    while matched < n and i + matched < len(have) and have[i + matched] == block[matched]:
        matched += 1
    return ("absent", old_start, matched)


def triage(path):
    """Classify every hunk of a patch against the current tree.

    applies        - its pre-image is in the file (and where it sits)
    already        - its post-image is already in the file: the work has landed
    absent         - neither: the patch was cut against a different tree
    """
    name = os.path.basename(path)
    lines = read_lines(path)
    per_file = hunks_by_file(lines)
    base = base_commit(path, lines)

    def evaluate(root_extra):
        rows = []
        for patch_file, file_hunks in per_file.items():
            for line_no, old_start, block, is_new in file_hunks:
                if is_new and not block:
                    target = target_path(patch_file, root_extra)
                    rows.append((patch_file, line_no, "new-exists" if os.path.isfile(target) else "applies", 0, 0, 0))
                    continue
                where, at, matched = check_pre_image(patch_file, block, old_start, root_extra)
                rows.append((patch_file, line_no, where, at, matched, len(block)))
        return rows

    scored = [(sum(1 for r in evaluate(e) if r[2] in ("absent", "missing-file")), label, e)
              for label, e in ROOTS]
    scored.sort(key=lambda t: t[0])
    _, label, root_extra = scored[0]
    print(f"TRIAGE {name} (declared base {base or 'none'}, head {head_sha()[:7]}, root {label})")
    for patch_file, line_no, where, at, matched, total in evaluate(root_extra):
        if where in ("exact", "drift"):
            shift = "" if where == "exact" else f" (shifted: sits at {at}, patch says {line_no and at})"
            print(f"  {patch_file} hunk@patch-line {line_no}: applies{shift}")
            continue
        if where == "new-exists":
            print(f"  {patch_file}: new file, already exists at the head - inspect by hand")
            continue
        if where == "applies" and total == 0:
            print(f"  {patch_file}: new file, absent at the head - applies")
            continue
        target = target_path(patch_file, root_extra)
        if os.path.isfile(target):
            have = read_lines(target)
            added = added_lines(lines, line_no)
            if added:
                for i in range(len(have) - len(added) + 1):
                    if have[i:i + len(added)] == added:
                        print(f"  {patch_file} hunk@patch-line {line_no}: ALREADY PRESENT, "
                              f"its added lines sit at {i + 1}-{i + len(added)}")
                        break
                else:
                    print(f"  {patch_file} hunk@patch-line {line_no}: DOES NOT APPLY "
                          f"({matched} of {total} pre-image lines match at {at})")
                continue
        print(f"  {patch_file} hunk@patch-line {line_no}: DOES NOT APPLY "
              f"({matched} of {total} pre-image lines match at {at})")


def added_lines(lines, hunk_line_no):
    """The added lines ('+') of the hunk starting at hunk_line_no."""
    out = []
    started = False
    for n, line in enumerate(lines, 1):
        if n == hunk_line_no:
            started = True
            continue
        if not started:
            continue
        if line.startswith(("diff --git", "@@")):
            break
        if line.startswith("+"):
            out.append(line[1:])
    return out


def post_image_lines(lines, hunk_line_no):
    """The hunk's result, as lines: context kept, removals dropped, additions added.

    Searching for the added lines alone is not enough: a one-line addition like
    `"additionalProperties": false` appears in fifty other places in a big file, and
    a check that matches any of them calls a patch applied when it has not been. The
    context lines are what make the block unique, so they travel with it.
    """
    out = []
    started = False
    for n, line in enumerate(lines, 1):
        if n == hunk_line_no:
            started = True
            continue
        if not started:
            continue
        if line.startswith(("diff --git", "@@")):
            break
        if line.startswith("+++") or line.startswith("---"):
            continue
        if line.startswith("+"):
            out.append(line[1:])
        elif line.startswith("-"):
            continue
        elif line.startswith(" "):
            out.append(line[1:])
    return out


def removed_runs(lines, hunk_line_no):
    """The removed lines of one hunk, split at every context/added line between them.

    A hunk is not a contiguous deletion: `-a`, three context lines and `-b` in one
    hunk are two deletions. Each run is what has to be absent from the tree.
    """
    runs, current, started = [], [], False
    for n, line in enumerate(lines, 1):
        if n == hunk_line_no:
            started = True
            continue
        if not started:
            continue
        if line.startswith(("diff --git", "@@")):
            break
        if line.startswith("-") and not line.startswith("---"):
            current.append(line[1:])
            continue
        if current:
            runs.append(current)
            current = []
    if current:
        runs.append(current)
    return runs


def removed_lines(lines, hunk_line_no):
    """The removed lines ('-') of the hunk starting at hunk_line_no."""
    out = []
    started = False
    for n, line in enumerate(lines, 1):
        if n == hunk_line_no:
            started = True
            continue
        if not started:
            continue
        if line.startswith(("diff --git", "@@")):
            break
        if line.startswith("-") and not line.startswith("---"):
            out.append(line[1:])
    return out


ARB_TEMPLATE = "packages/reev_l10n/lib/l10n/app_en.arb"
GEN_EN = "packages/reev_l10n/lib/gen/app_localizations_en.dart"


def repo_root():
    try:
        return subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True,
                              text=True, check=True).stdout.strip()
    except Exception:
        return os.getcwd()


def arb_keys(path):
    """Every TOP-LEVEL key in an ARB file, and any key that appears twice in one object.

    Top-level only, both ways round. A catalog key is a key of the file's root
    object; nested objects reuse names like "type", "description" and
    "placeholders" under every key that has metadata, so counting those as
    catalog keys makes a new key look like it collides with the metadata block
    of an old one.
    """
    keys, dups = set(), []
    if not os.path.isfile(path):
        return keys, dups

    def hook(pairs):
        # One object's keys only: a duplicate is two entries under one key in the
        # same object, at whatever depth that object sits.
        local = set()
        for k, _v in pairs:
            if k in local:
                dups.append(k)
            local.add(k)
        return dict(pairs)

    try:
        data = json.load(open(path, encoding="utf-8"), object_pairs_hook=hook)
        if isinstance(data, dict):
            keys = set(data.keys())
    except Exception as exc:
        print(f"WARN cannot parse {path}: {exc}")
    return keys, dups


def brace_delta(text):
    """Net object/array depth change of one line, ignoring braces inside strings.

    ARB message values carry ICU placeholders - "Hello {name}" - so counting
    every brace on the line would read a string as structure.
    """
    delta, in_str, esc = 0, False, False
    for ch in text:
        if in_str:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
        elif ch in "{[":
            delta += 1
        elif ch in "}]":
            delta -= 1
    return delta


def depth_at(path, lineno):
    """Object depth at the start of 1-based line `lineno` of `path` (0 if unreadable)."""
    try:
        with open(path, encoding="utf-8") as fh:
            depth = 0
            for i, line in enumerate(fh, 1):
                if i >= lineno:
                    break
                depth += brace_delta(line)
            return depth
    except Exception:
        return 0


def gen_getters(path):
    if not os.path.isfile(path):
        return set()
    return set(re.findall(r"String get (\w+)", open(path, encoding="utf-8").read()))


def catalog_key_check(lines):
    """A patch may not add a catalog key that is already in the ARB.

    Top-level object keys only. A catalog key is a key of the ARB's root object;
    the nested keys inside an @-metadata block ("description", "placeholders",
    "type", "turnOrdinal") are not catalog keys, and reading them as if they
    were makes the house style for any key with placeholders - metadata written
    across several lines - fail as a duplicate of itself. One-line metadata and
    multi-line metadata are the same JSON and must pass the same way.

    Two entries under one key in a single JSON object is silent: the last one
    wins, so the patch rewrites a string that already landed and someone else
    may depend on. The defect is a duplicate WITHIN the file being patched, so
    that is what is checked: the key's own base file, not the template. A key
    that is already in app_en.arb and gains its Arabic in app_ar.arb is the
    normal operation, not a duplicate, and reading it as one made the whole
    Arabic catalog unlandable.

    A key whose line is rewritten in place (the usual comma added when a key is
    appended) is an edit, not an addition: the key only counts as added when it
    gains a value the patch does not also remove.
    """
    root = repo_root()
    gained = {}          # (file, key) -> set of values the patch adds
    lost = {}            # (file, key) -> set of values the patch removes
    cur = None
    depth = 0            # object depth at the start of the line being read
    for line in lines:
        if line.startswith("diff --git "):
            cur = line.split(" b/")[-1].strip()
            depth = 0
            continue
        if not cur or line.startswith(("+++", "---")):
            continue
        if line.startswith("@@"):
            # Seed the depth from the base file, so "top level" means the root
            # object even when the hunk starts inside a nested one.
            h = re.match(r"@@ -(\d+)", line)
            depth = depth_at(os.path.join(root, cur), int(h.group(1))) if h else 0
            continue
        if not cur.endswith(".arb"):
            continue
        at_top = depth == 1
        body = line[1:]
        m = re.match(r'([-+])\s*"([^"]+)"\s*:\s*(.*)$', line)
        if m and at_top:
            sign, key, value = m.group(1), m.group(2), m.group(3).rstrip().rstrip(",")
            bucket = gained if sign == "+" else lost
            bucket.setdefault((cur, key), []).append(value)
        depth += brace_delta(body)

    problems = []
    en_keys, en_dups = arb_keys(os.path.join(root, ARB_TEMPLATE))
    if en_dups:
        # Pre-existing in the tree, not this patch's doing: say so, do not refuse it.
        print(f"WARN {ARB_TEMPLATE} already carries duplicate key(s) from an earlier landing: "
              f"{', '.join(sorted(set(en_dups)))}")
    gen = gen_getters(os.path.join(root, GEN_EN))
    base_keys = {}       # file -> the top-level keys that file already carries
    for (f, k), values in gained.items():
        lost_here = lost.get((f, k), [])
        if f not in base_keys:
            base_keys[f], _ = arb_keys(os.path.join(root, f))
        mine = base_keys[f]
        # The file's own entries under this key after the patch. An in-place edit removes one
        # and adds one; a duplicate adds a second under a key that is already there.
        entries = (1 if k in mine else 0) - len(lost_here) + len(values)
        if entries <= 1:
            if f == ARB_TEMPLATE and k not in mine and not k.startswith("@") and k in gen:
                problems.append(f"{f}: catalog key {k} is already generated in {GEN_EN}")
            continue
        if k.startswith("@"):
            problems.append(f"{f}: the metadata entry {k} is already in {f}")
            continue
        problems.append(
            f"{f}: catalog key {k} is already in {f}. Adding it again is a "
            "duplicate JSON key inside one object - last-wins, silent, and it rewrites "
            "the string that is already there. Use a new key.")
    return problems



DECL = re.compile(
    r"^\s*(?:(?:abstract|base|final|sealed|interface|mixin)\s+)*"
    r"(class|mixin|enum|extension|typedef)\s+([A-Za-z_]\w*)")
FUNC_DECL = re.compile(
    r"^(?:[A-Za-z_][\w<>?,\[\]\. ]*?\s+)?([a-z_]\w*)\s*(?:<[^>]*>)?\s*\(")
KEYWORDS = {
    "if", "for", "while", "switch", "return", "catch", "assert", "await", "new",
    "super", "this", "else", "try", "do", "throw", "case", "when", "with", "extends",
    "implements", "on", "is", "as", "in", "yield", "final", "const", "var", "late",
}
SKIP_DIRS = {".git", "build", ".dart_tool", "node_modules", "target", ".gradle",
             ".idea", ".vscode", "Pods", ".pub-cache", ".symlinks"}
SKIP_EXT = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".ttf", ".otf", ".woff",
            ".woff2", ".so", ".a", ".jar", ".zip", ".gz", ".pdf", ".bin", ".apk",
            ".keystore", ".jks", ".mp3", ".mp4", ".wav", ".lock"}


def declaration_name(line, path=""):
    """The name a line declares, or None.

    Types are recognised in any file: class, mixin, enum, extension and typedef
    are declaration keywords wherever they appear. Top-level functions are only
    read in .dart files and only when the line is a signature (it ends on one of
    { ; => , ), because in other languages a top-level call looks exactly like a
    declaration and would make the check useless.
    """
    m = DECL.match(line)
    if m:
        return m.group(2)
    if not path.endswith(".dart"):
        return None
    if line[:1].isspace() or not line.strip():
        return None
    if not line.rstrip().endswith(("{", ";", "=>", ",", "(")):
        # A wrapped parameter list ends its first line at "(": the declaration is
        # real and the name is on it, so reading only complete signatures called a
        # reformatted function a REMOVED one - "removes _mount" for a patch that
        # only split its parameters across lines.
        return None
    m = FUNC_DECL.match(line)
    if m and m.group(1) not in KEYWORDS:
        return m.group(1)
    return None


def strip_noise(line):
    """Drop // comments and string literals so a name in prose is not a reference."""
    out = []
    i = 0
    quote = None
    while i < len(line):
        ch = line[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
            i += 1
            continue
        if ch in ("'", '"'):
            quote = ch
            i += 1
            continue
        if line.startswith("//", i):
            break
        out.append(ch)
        i += 1
    return "".join(out)


def param_list(line):
    """A declaration's parameter list, whitespace-normalised, or None.

    Comparing this rather than the whole line is what separates a change a caller
    can see from one it cannot. A rename, a removal and a parameter change all
    still fire; a superclass swap, a modifier and a reformat do not, because the
    caller sees none of them. Reading the whole line made the flag fire on every
    StatefulWidget -> ConsumerStatefulWidget conversion with live call sites, and
    a check that fires on correct input teaches lanes to pass --allow-* by habit.
    """
    i = line.find("(")
    if i < 0:
        return None
    depth = 0
    for j in range(i, len(line)):
        if line[j] == "(":
            depth += 1
        elif line[j] == ")":
            depth -= 1
            if depth == 0:
                return " ".join(line[i:j + 1].split())
    return None


def split_params(sig):
    """[(group, text)] for a parameter list, groups positional/named/optional."""
    if not sig:
        return None
    body = sig.strip()
    if body.startswith("(") and body.endswith(")"):
        body = body[1:-1]
    parts, depth, cur = [], 0, ""
    for ch in body:
        if ch in "<({[":
            depth += 1
        elif ch in ">)}]":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    out, group = [], "positional"
    for part in parts:
        t = part.strip()
        if not t:
            continue
        if t.startswith("{"):
            group, t = "named", t[1:].strip()
        elif t.startswith("["):
            group, t = "optional", t[1:].strip()
        if t.endswith("}"):
            t = t[:-1].strip()
        if t.endswith("]"):
            t = t[:-1].strip()
        if t:
            out.append((group, " ".join(t.split())))
    return out


def only_adds_optional(old_sig, new_sig):
    """True when the new parameter list only ADDS parameters a caller may omit.

    Every old parameter must still be there, in the same group and the same text,
    and every added one must be optional: inside `{}` (Dart requires named
    parameters to be optional unless marked `required`), inside `[]`, or carrying
    a default. Anything else - a reorder, a retype, a removal, a required
    positional addition - is a change a caller can notice.
    """
    old, new = split_params(old_sig), split_params(new_sig)
    if old is None or new is None or len(new) < len(old):
        return False
    for (og, ot), (ng, nt) in zip(old, new):
        if og != ng or ot != nt:
            return False
    for group, text in new[len(old):]:
        if group == "named":
            if text.startswith("required "):
                return False
        elif group == "optional":
            continue
        elif "=" not in text:
            return False
    return True


def gone_declarations(lines):
    """Names a patch removes outright, and names whose declaration line it changes."""
    removed, added = {}, {}
    current = ""

    def joined(i):
        """The declaration at lines[i], its parameter list joined across continuations.

        A wrapped signature ends its first line at `(` or `,` and the parameters
        that follow are exactly the ones a caller sees. Reading only the first
        line gave param_list None, and None != a real list, so every wrapped
        signature read as "changed" and could never be recognised as a change a
        caller cannot notice. Measured on 0021, whose `stateWith` gains two
        optional parameters across three lines.
        """
        sign = lines[i][0]
        text = lines[i][1:]
        j = i + 1
        while (param_list(text) is None and "(" in text and len(text) < 2000
               and j < len(lines) and lines[j].startswith(sign)):
            text += " " + lines[j][1:]
            j += 1
        return text, j

    i = 0
    while i < len(lines):
        line = lines[i]
        if line.startswith("diff --git"):
            current = line.split(" b/")[-1].strip()
            i += 1
            continue
        if line.startswith("---") or line.startswith("+++"):
            if line.startswith("+++ b/"):
                current = line[6:].strip()
            i += 1
            continue
        if line.startswith("-"):
            text, nxt = joined(i)
            name = declaration_name(text, current)
            if name:
                removed.setdefault(name, (text, current))
            i = nxt
            continue
        if line.startswith("+"):
            text, nxt = joined(i)
            name = declaration_name(text, current)
            if name:
                added.setdefault(name, (text, current))
            i = nxt
            continue
        i += 1
    gone = {n: f for n, (_l, f) in removed.items() if n not in added}
    changed, additive = {}, {}
    for n, (old_line, decl_file) in removed.items():
        if n not in added:
            continue
        old_params, new_params = param_list(old_line), param_list(added[n][0])
        # Two declarations with no parameter list (a class header, a field) are
        # not compared at all: the only thing that can differ there is the shape
        # this check is deliberately not about.
        if old_params is None and new_params is None:
            continue
        if old_params != new_params:
            changed[n] = decl_file
            if only_adds_optional(old_params, new_params):
                additive[n] = (old_line, added[n][0])
    return gone, changed, additive


DART_DIRECTIVE = re.compile(r"""^\s*(import|export|part)\s+['"]([^'"]+)['"]""")


def dart_package_roots(root):
    """package name -> its lib/ directory, for every pubspec in the tree."""
    roots = {}
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        if "pubspec.yaml" not in filenames:
            continue
        try:
            with open(os.path.join(dirpath, "pubspec.yaml"), encoding="utf-8",
                      errors="ignore") as fh:
                text = fh.read()
        except OSError:
            continue
        m = re.search(r"^name:\s*([A-Za-z_][A-Za-z0-9_]*)", text, re.M)
        if m:
            roots.setdefault(m.group(1), os.path.join(dirpath, "lib"))
    return roots


def dart_resolve(uri, src_path, roots):
    """(repo-relative target or None, ambiguous) for one import/export/part uri."""
    if uri.startswith("dart:"):
        return None, False
    if uri.startswith("package:"):
        pkg, _, rest = uri[len("package:"):].partition("/")
        lib = roots.get(pkg)
        if lib is None:
            # An external package: nothing in this tree can be resolved through it.
            return None, False
        return os.path.normpath(os.path.join(lib, rest)), False
    target = os.path.normpath(os.path.join(os.path.dirname(src_path), uri))
    if not os.path.isfile(target):
        return target, True
    return target, False


def dart_can_see(src_rel, decl_rel, root, roots):
    """Whether a Dart file could resolve a declaration made in decl_rel.

    A reference only counts against a declaration if the referring file could see
    it: the same file, a directive naming the declaring file, or a directive
    naming a file that exports the declaring file (the barrel, followed one
    level). Anything the resolver cannot decide keeps the reference, because a
    false positive costs a lane one flag while a false negative lets a real break
    through.

    Why this exists: `stateWith` is declared in ten separate files under app/test,
    each with its own copy. Counting every file that says `stateWith` made a
    patch that changed one copy's parameters fail with 71 survivors, none of which
    could see the declaration it changed. The check was right about `populated`
    for a parsing reason and wrong about this one for a structural reason.
    """
    if src_rel == decl_rel:
        return True
    src = os.path.join(root, src_rel)
    try:
        with open(src, encoding="utf-8", errors="ignore") as fh:
            body = fh.read().split("\n")
    except OSError:
        return True
    named = []
    for line in body:
        m = DART_DIRECTIVE.match(line)
        if not m:
            continue
        target, ambiguous = dart_resolve(m.group(2), src, roots)
        if ambiguous:
            return True
        if target is None:
            continue
        rel = os.path.relpath(target, root).replace(os.sep, "/")
        if rel == decl_rel:
            return True
        named.append(rel)
    for rel in named:
        try:
            with open(os.path.join(root, rel), encoding="utf-8", errors="ignore") as fh:
                bbody = fh.read().split("\n")
        except OSError:
            return True
        for line in bbody:
            m = DART_DIRECTIVE.match(line)
            if not m or m.group(1) != "export":
                continue
            target, ambiguous = dart_resolve(m.group(2), os.path.join(root, rel), roots)
            if ambiguous:
                return True
            if target is None:
                continue
            if os.path.relpath(target, root).replace(os.sep, "/") == decl_rel:
                return True
    return False


def is_call_only(line, symbol, path=""):
    """Whether every mention of `symbol` on this line is a call.

    A tear-off - `stateWith` passed as a value rather than called - is a
    reference to the function's type, so adding a parameter breaks it even when
    every call site compiles. This is the one shape that keeps an
    additive-optional change firing.
    """
    if declaration_name(line, path) == symbol:
        return False
    body = strip_noise(line)
    found = False
    for m in re.finditer(r"\b" + re.escape(symbol) + r"\b", body):
        found = True
        rest = body[m.end():].lstrip()
        if rest.startswith("<"):
            depth = 0
            for i, ch in enumerate(rest):
                if ch == "<":
                    depth += 1
                elif ch == ">":
                    depth -= 1
                    if depth == 0:
                        rest = rest[i + 1:].lstrip()
                        break
        if not rest.startswith("("):
            return False
    return found


def tree_references(symbol, skip_lines, decl_file=None, bare_only=False):
    """Dart files (and counts) that still name `symbol`, outside skip_lines[file] ranges.

    A plain word-boundary search with comments and string literals removed. It is
    not scope-aware - a false positive costs a lane one grep - but it does not
    count a file that could not see the declaration: see dart_can_see. It IS
    language-aware, because the declaration it looks for came out of a .dart file:
    see the extension filter below.
    """
    pattern = re.compile(r"\b" + re.escape(symbol) + r"\b")
    root = repo_root()
    hits = {}
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if os.path.splitext(fn)[1].lower() in SKIP_EXT:
                continue
            # A declaration this check can fire on is read out of Dart source
            # (declaration_name), so a reference to it is Dart source too. The
            # word in a README sentence or a Python comment is not a call site:
            # counting prose made `populated` fail on a pdf plugin's SKILL.md and
            # on an xlsx.py, and the only way through was --allow-live-references,
            # which is a check nobody reads.
            if not fn.endswith(".dart"):
                continue
            full = os.path.join(dirpath, fn)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            ranges = skip_lines.get(rel)
            if ranges is None:
                ranges = []
            try:
                with open(full, "r", encoding="utf-8", errors="ignore") as fh:
                    body = fh.read().split("\n")
            except OSError:
                continue
            count = 0
            for n, text in enumerate(body, 1):
                if not pattern.search(text):
                    continue
                if not pattern.search(strip_noise(text)):
                    continue
                if any(lo <= n <= hi for lo, hi in ranges):
                    continue
                if bare_only and is_call_only(text, symbol, rel):
                    continue
                count += 1
            if count:
                hits[rel] = count
    if decl_file is not None and hits:
        roots = dart_package_roots(root)
        kept, dropped = {}, {}
        for rel, count in hits.items():
            if dart_can_see(rel, decl_file, root, roots):
                kept[rel] = count
            else:
                dropped[rel] = count
        if dropped:
            where = ", ".join(f"{f} ({c})" for f, c in sorted(dropped.items())[:6])
            print(f"NOTE `{symbol}`: {sum(dropped.values())} reference(s) in "
                  f"{len(dropped)} file(s) cannot see the declaration in {decl_file} - "
                  f"their own same-named declarations, no import path to it - and are "
                  f"not counted: {where}")
        hits = kept
    return hits


def live_reference_check(name, lines, touched, allow):
    """Refuse a patch that deletes or reshapes a declaration something still uses."""
    gone, changed, additive = gone_declarations(lines)
    if not gone and not changed:
        return True
    per_file = hunks_by_file(lines)
    skip_lines = {}
    for patch_file, file_hunks in per_file.items():
        key = patch_file[2:] if patch_file.startswith(("a/", "b/")) else patch_file
        ranges = skip_lines.setdefault(key, [])
        for _line_no, old_start, block, _is_new in file_hunks:
            if block:
                ranges.append((old_start, old_start + len(block) - 1))
        alt = "backend/" + key
        if os.path.isfile(os.path.join(repo_root(), alt)):
            skip_lines[alt] = ranges
    ok = True
    for symbol, decl_file in list(gone.items()) + list(changed.items()):
        if symbol in additive:
            # The change only adds parameters a caller may omit, so a call site
            # cannot break. A reference that is not a call still can: a tear-off
            # is the function's type, and its type just moved.
            torn = tree_references(symbol, skip_lines, decl_file, bare_only=True)
            if torn:
                where = ", ".join(f"{f} ({c})" for f, c in sorted(torn.items())[:6])
                print(f"FAIL {name}: `{symbol}` only gains optional parameters, so its "
                      f"call sites still compile, but {sum(torn.values())} reference(s) "
                      f"are not calls and a tear-off of it is a reference to its type: "
                      f"{where}. A function value passed or stored elsewhere stops "
                      "type-checking when the signature moves. Carry those references "
                      "in the patch, or pass --allow-live-references once you have "
                      "checked them.")
                ok = False
                continue
            print(f"NOTE `{symbol}`: the change only adds optional parameters and every "
                  "surviving reference is a call, so no caller can notice it")
            continue
        hits = tree_references(symbol, skip_lines, decl_file)
        # Dart privacy is per LIBRARY, and a library is a file. A private name
        # (_mount) declared in six test files is six unrelated symbols, so a
        # reference in another file cannot reach the one this patch touches.
        # Counting them made the flag fire on a patch that removed nothing of
        # the sort, twice in one night on the same common name.
        if symbol.startswith("_"):
            other = {f: c for f, c in hits.items() if f != decl_file}
            if other:
                print(f"NOTE {name}: `{symbol}` is private, so the "
                      f"{sum(other.values())} reference(s) in "
                      f"{', '.join(sorted(other)[:4])} are separate per-library "
                      "declarations and are not counted against this one")
            hits = {f: c for f, c in hits.items() if f == decl_file}
        if not hits:
            continue
        where = ", ".join(f"{f} ({c})" for f, c in sorted(hits.items())[:6])
        total = sum(hits.values())
        what = ("removes" if symbol in gone else "changes the signature of")
        print(f"FAIL {name}: {what} `{symbol}`, and {total} reference(s) survive "
              f"outside the lines the patch touches: {where}. A declaration that is gone "
              "but still named does not compile, and a changed signature can compile and "
              "still change what a caller does. Carry those call sites in the patch, or "
              "pass --allow-live-references once you have checked them.")
        ok = False
    if not ok and allow:
        print("WARN the surviving references above are allowed for this landing")
        return True
    return ok


BINARY_EXT = re.compile(
    r"\.(png|jpe?g|gif|webp|ico|bmp|tiff?|ttf|otf|woff2?|zip|gz|tgz|jar|so|a|"
    r"dylib|pdf|mp3|mp4|wav|keystore|jks|bin|wasm|db|sqlite3?)$", re.IGNORECASE)


def binary_sections(lines):
    """[(path, has_git_binary, has_text_hunks, has_bare_note)] per binary file.

    Only files whose name says they carry bytes are returned; a patch with no
    such file costs nothing here.
    """
    out = []
    state = {"path": None, "section": []}
    has_git_headers = any(l.startswith("diff --git ") for l in lines)

    def flush():
        path = state["path"]
        section = state["section"]
        # A placeholder section is binary evidence whatever the path is called:
        # keying only on the extension let an extensionless asset through.
        says_binary = any(l.startswith("Binary files") for l in section)
        if path is not None and (BINARY_EXT.search(path) or says_binary):
            body = "\n".join(section)
            out.append((path,
                        "GIT binary patch" in body,
                        any(l.startswith("@@") for l in section),
                        "Binary files" in body))

    for line in lines:
        if line.startswith("diff --git "):
            flush()
            parts = line.split()
            state = {"path": parts[3][2:] if len(parts) == 4 else None,
                     "section": []}
            continue
        if line.startswith("--- a/") and not has_git_headers:
            flush()
            state = {"path": None, "section": []}
            continue
        if state["path"] is None and line.startswith("+++ b/"):
            state["path"] = line[len("+++ b/"):].strip()
        state["section"].append(line)
    flush()
    return out


def verify(path, allow_stale_base=False, allow_live_refs=False, earlier_files=None):
    name = os.path.basename(path)
    if not os.path.isfile(path):
        print(f"FAIL {name}: not a file")
        return False
    lines = read_lines(path)

    hits = placeholders(lines)
    if hits:
        print(f"FAIL {name}: skeleton placeholder marker on hunk line(s) "
              f"{', '.join(map(str, hits))} of the patch. This patch was cut "
              "against a skeleton, not the real tree: re-cut it from verbatim "
              "regions.")
        return False

    dropped = trailer_position(lines)
    if dropped:
        where = ", ".join(f"{key} at patch line {n}" for n, key in dropped)
        print(f"FAIL {name}: the trailer block sits BELOW the '---' separator ({where}). "
              "`git am` keeps the message above that line and drops everything under it, so "
              "the commit this patch produces carries none of those trailers while this "
              "check reads them and passes. Move the block above '---', directly under the "
              "body, and re-cut. Four patches cut on 2026-12-10 had their trailers restored "
              "by hand for exactly this, and nothing in this file said so.")
        return False

    counts = hunk_counts(lines)
    if counts:
        for line_no, path, od, oseen, nd, nseen in counts:
            print(f"FAIL {name}: hunk at patch line {line_no} ({path}) declares -{od} +{nd} "
                  f"but emits {oseen} old-side and {nseen} new-side lines. The count is what "
                  "tells an applier where the hunk ends; with a wrong one it reads past the "
                  "hunk and then searches every file for a block that is in none of them. "
                  "Re-cut the hunk with its real counts.")
        return False

    # Before the base is even looked at: a patch that has landed will always also
    # look like a patch whose files moved, and the more specific answer must win.
    present, absent, done_files = already_applied_state(lines)
    if present and not absent:
        where = commit_that_touched(done_files)
        ALREADY_APPLIED.add(name)
        print(f"ALREADY APPLIED {name}: every hunk's post-image is already in the tree "
              f"({present} of {present}), so placing it again would be a no-op."
              + (f" The most recent commit touching {', '.join(sorted(done_files)[:3])} is "
                 f"{where}." if where else "")
              + " Nothing to place; if the lane expected this to be a change, it has been "
                "superseded.")
        return False
    if present and absent:
        print(f"FAIL {name}: PARTIALLY APPLIED - {present} hunk(s) already have their "
              f"post-image in the tree and {absent} do not"
              + (f" ({', '.join(sorted(done_files))} are complete)" if done_files else "")
              + f", read against {tree_label()}"
              + ". Two different situations produce this line and they are not the same "
              "finding. (a) The patch is half in the tree: a half-applied patch is how one "
              "file ends up carrying two versions of one function - re-cut it against the "
              "head and read every file it touches by hand before placing anything. "
              "(b) The patch is mid-chain and was read against a LATER tree: a following "
              "patch in the same files overwrites these post-images, so the count is the "
              "chain's work, not a defect. Read it against its predecessor instead - a "
              "worktree at that commit, or the chain in order - before reporting it as "
              "either. This line cannot tell (a) from (b) on its own.")
        return False

    base = base_commit(path, lines)
    if base is None:
        print(f"FAIL {name}: the patch does not declare the commit it was cut against. Add a "
              "'Base-Commit: <sha>' line to the patch preamble, or a "
              f"'{name}.base' sidecar. A patch cut against a stale base can carry a revert "
              "of work that already landed.")
        return False
    resolved = resolve_commit(base)
    if resolved is None:
        # A base that is not a commit here is a scratch or unmerged stack head, which
        # is a fact about provenance, not about the patch: the hunks are still checked
        # below, and that check is what decides. Two lanes hit this warning before the
        # real answer tonight, so it is a NOTE and the run continues.
        print(f"NOTE {name}: declares base {base}, which is not a commit in this clone "
              "(a scratch or unmerged stack head - a commit that exists only in the "
              "lane's own working copy). Declare the nearest UPSTREAM commit the stack "
              "sits on instead: the pre-image check reads the tree, not the base, so a "
              "patch cut from a local stack still passes there. The content checks below "
              "decide this patch.")
        resolved = None
    head = head_sha()
    if resolved is not None and resolved != head:
        # A base behind the head is only a problem when the ground under THIS patch
        # moved. The check is the same either way - every hunk is read against the
        # current tree - but the verdict now says which of the two situations it is,
        # so a patch is not failed for a commit that touched other files, and is not
        # waved through for one that touched its own.
        patch_files = set(diff_files(lines))
        moved = files_changed_between(resolved, head)
        behind = commit_count_between(resolved, head)
        overlap = sorted(patch_files & moved) if moved is not None else []
        if overlap:
            # "changed in that range" was read as branch history and sent a lane
            # looking for a commit that was only ever local. Say what was actually
            # compared: the declared base against the tree this check read, which
            # carries whatever local commits the reader has not pushed.
            where = (f"{len(overlap)} of the {len(patch_files)} file(s) it touches changed "
                     f"between base {resolved[:7]} and the tree this check read "
                     f"({behind} commit(s) ahead of the base, including any local commits "
                     f"not on origin): {', '.join(overlap[:4])}"
                     f"{', ...' if len(overlap) > 4 else ''}")
            if allow_stale_base:
                print(f"WARN {name}: the patch declares base {resolved[:7]} and the head is "
                      f"{head[:7]}, and {where}. Accepted on the record: --allow-stale-base "
                      "does not skip the check, it says the reader has seen this and takes "
                      "responsibility for the overlap. Every hunk below is still read "
                      "against the current tree.")
            else:
                # A patch cut against THIS tree but carrying an older Base-Commit line is a
                # re-cut with stale metadata, not a stale patch: every hunk's pre-image is
                # verbatim here, so it cannot revert anything. Only a patch whose pre-images
                # are NOT here can, and that one still refuses below.
                def _fits(pf, block, old_start):
                    # exact only: a shifted pre-image (drift) is not proof the patch was
                    # cut from this tree, and that is the case the refusal exists for.
                    return any(check_pre_image(pf, block, old_start, extra)[0] == "exact"
                               for _, extra in ROOTS)
                verbatim = True
                for pf, hs in hunks_by_file(lines).items():
                    for _ln, old_start, block, is_new in hs:
                        if is_new and not block:
                            continue
                        if not _fits(pf, block, old_start):
                            verbatim = False
                if verbatim:
                    print(f"NOTE {name}: cut against {resolved[:7]} and the tree this check read "
                          f"is {head[:7]}, and {where}. Every hunk's pre-image is verbatim in this "
                          "tree, so this is a re-cut carrying an older Base-Commit line rather than "
                          "a patch that can revert what landed after its base.")
                else:
                    print(f"FAIL {name}: cut against {resolved[:7]}, but the tree this check "
                          f"read is {head[:7]}, and {where}. Re-cut it against the head: a patch "
                          "whose own files moved under it can pass its hunks and still revert "
                          "work that landed after it.")
                    return False
        elif moved is None:
            print(f"WARN {name}: the patch declares base {resolved[:7]} and the head is "
                  f"{head[:7]}. Git could not list the files between them, so this says "
                  "nothing about whether this patch's own files moved. Every hunk below is "
                  "still read against the current tree.")
        else:
            n = len(patch_files)
            print(f"WARN {name}: the patch declares base {resolved[:7]} and the head is "
                  f"{head[:7]} - behind by {behind if behind is not None else '?'} commit(s) - "
                  f"and none of them touch this patch's {n} file(s)"
                  f"{(' (' + ', '.join(sorted(patch_files)[:3]) + (', ...' if n > 3 else '') + ')') if n else ''}"
                  ". So every hunk below is checked against a tree in which this patch's own "
                  "files are unchanged. The check is not weaker; what moved is elsewhere.")

    files = diff_files(lines)
    if not files:
        print(f"FAIL {name}: no diff headers, nothing to check")
        return False
    if not any(l.startswith("diff --git ") for l in lines):
        print(f"FAIL {name}: the patch has no 'diff --git' header. Re-cut it with "
              "`git diff --binary` or `git format-patch --binary`. A patch of bare "
              "---/+++ pairs does apply, which is why this is easy to miss, but "
              "nothing about its binary content is examined: sections are delimited "
              "by the header, so a 'Binary files ... differ' placeholder inside one "
              "would never be looked at, and file modes and renames are lost.")
        return False
    said = declared_files(path, lines)
    if said is None:
        print(f"FAIL {name}: the patch does not say which files it touches. Add a "
              "Declared-Files block to the preamble, or a "
              f"'{name}.files' sidecar next to it. Three forms are accepted: "
              "one path per line indented under the header, comma-separated on the "
              "header line, or space-separated on the header line. A count may follow "
              "the header in parentheses and is checked against the block.")
        return False
    def norm(p):
        p = p.replace("\\", "/")
        while p.startswith("./"):
            p = p[2:]
        if p.startswith("a/") or p.startswith("b/"):
            p = p[2:]
        if p.startswith("backend/"):
            p = p[len("backend/"):]
        return p

    touched = {norm(f) for f in files}
    said_norm = {norm(d) for d in said}
    extra = sorted(said_norm - touched)
    undeclared = sorted(touched - said_norm)
    if extra:
        print(f"FAIL {name}: declares {', '.join(extra)}, which the patch does not touch")
        return False
    if undeclared:
        print(f"FAIL {name}: touches {', '.join(undeclared)} without declaring it")
        return False
    claimed = declared_count(lines)
    if claimed is not None and claimed != len(said):
        print(f"FAIL {name}: the preamble says {claimed} declared files, but the block lists "
              f"{len(said)}. A count in the header is a claim, and this one is wrong.")
        return False

    for bpath, has_git, has_hunks, has_bare in binary_sections(lines):
        if has_git:
            continue
        if has_hunks:
            print(f"FAIL {name}: {bpath} is a binary file but the patch carries it as a "
                  "text hunk. The bytes that land are not the image, so the file looks "
                  "present and compares as garbage - placement passes and the next golden "
                  "run fails on a master nobody can read. Re-cut with `git diff --binary` "
                  "so the image travels in a GIT binary patch section.")
            return False
        if has_bare:
            print(f"FAIL {name}: {bpath} is a binary file and the patch only says it differs "
                  "('Binary files ... differ'), which carries none of the bytes - applying "
                  "it cannot reproduce the file. Re-cut with `git diff --binary`.")
            return False
        print(f"FAIL {name}: {bpath} is a binary file and the patch carries no data for it "
              "at all. Re-cut with `git diff --binary`.")
        return False

    if not live_reference_check(name, lines, touched, allow_live_refs):
        return False

    dup = catalog_key_check(lines)
    if dup:
        for problem in dup:
            print(f"FAIL {name}: {problem}")
        return False

    # Which root do this patch's own context lines actually live under? Check the
    # pre-image first: it names the hunk that is wrong, where `git apply` only
    # says the patch does not apply.
    findings = {}
    per_file = hunks_by_file(lines)
    for label, root_extra in ROOTS:
        bad = []
        drifts = []
        for patch_file, file_hunks in per_file.items():
            for line_no, old_start, block, is_new in file_hunks:
                if is_new and not block:
                    # A new file has no pre-image; there is nothing to match.
                    continue
                where, at, matched = check_pre_image(patch_file, block, old_start, root_extra)
                if where in ("absent", "missing-file"):
                    bad.append((line_no, patch_file, old_start, matched, len(block)))
                elif where == "drift":
                    drifts.append((line_no, patch_file, old_start, at))
        findings[label] = (root_extra, bad, drifts)

    workable = [(label, v) for label, v in findings.items() if not v[1]]
    if not workable:
        label, (root_extra, bad, drifts) = min(
            findings.items(), key=lambda kv: (len(kv[1][1]), ROOTS.index((kv[0], kv[1][0]))))
        refused = False
        for line_no, patch_file, old_start, matched, total in bad:
            # A hunk whose PRE-image is gone but whose POST-image is in the tree is
            # not a bad cut: the work has landed. That distinction is the one that
            # decides whether a human should look, so it is made here and not only
            # under --triage.
            landed_at = None
            target = target_path(patch_file, root_extra)
            added = added_lines(lines, line_no) if os.path.isfile(target) else []
            if added:
                have = read_lines(target)
                for i in range(len(have) - len(added) + 1):
                    if have[i:i + len(added)] == added:
                        landed_at = (i + 1, i + len(added))
                        break
            if landed_at:
                print(f"ALREADY PRESENT {name}: hunk at patch line {line_no} ({patch_file}) - "
                      f"its added lines sit at {landed_at[0]}-{landed_at[1]}. The work this "
                      "hunk does is already in the tree, so the patch has landed or a "
                      "superseding commit did the same thing. Nothing to place.")
                continue
            declared = base_commit(path, lines)
            at_base = pre_image_at_base(declared, patch_file, block, root_extra) if declared else None
            if at_base:
                print(f"NOTE {name}: hunk at patch line {line_no} ({patch_file}) does not match "
                      f"at the tip but matches its declared base {declared[:12]} at line {at_base}. "
                      "The patch is cut for that base and its pre-image is verbatim there, so this "
                      "is a base behind the tip rather than a bad cut.")
                continue
            refused = True
            print(f"FAIL {name}: hunk at patch line {line_no} ({patch_file}) does not "
                  f"appear verbatim in the tree: {matched} of its {total} pre-image "
                  f"lines match at line {old_start}, the rest are not there. The patch "
                  "was cut against a different tree; re-cut it from verbatim regions.")
            # A patch whose pre-image is another patch's post-image fails here, and
            # that failure is indistinguishable from a bad patch unless the tool says
            # so. It still refuses; it just names which earlier patch to try first.
            for earlier_name, earlier_paths in (earlier_files or {}).items():
                if patch_key(patch_file) in earlier_paths:
                    print(f"HINT {name}: {patch_file} was touched by {earlier_name}, which "
                          "already placed in this batch. If this patch stacks on that one, "
                          "apply them in order and run this check again - the refusal is an "
                          "ordering artefact, not a bad patch.")
        if refused:
            return False
        # Every bad hunk matched at its declared base: the patch is older than the tip, not wrong.
        workable = [(label, (root_extra, [], drifts))]
    if len(workable) > 1:
        # A patch whose hunks create files has no pre-image to place, so both
        # roots "work" and the context cannot choose between them. Choose the
        # root whose tree actually has the directory each file goes into.
        placed = []
        for label, v in workable:
            extra = v[0]
            dirs_ok = all(
                os.path.isdir(os.path.dirname(target_path(f, extra)) or ".")
                for f in files)
            if dirs_ok:
                placed.append((label, v))
        if len(placed) == 1:
            workable = placed
        else:
            said_root = declared_root(path, lines)
            if said_root:
                chosen = [(l, v) for l, v in workable if l == said_root]
                if chosen:
                    workable = chosen
                else:
                    print(f"FAIL {name}: the patch declares Patch-Root: {said_root}, which is "
                          f"not one of the roots its context fits ({', '.join(l for l, _ in workable)}).")
                    return False
            else:
                print(f"FAIL {name}: the patch's context fits more than one path root "
                      f"({', '.join(l for l, _ in workable)}); say which root it was cut against. "
                      "A create-only patch can settle this itself with a 'Patch-Root: repo' or "
                      "'Patch-Root: backend' line in the preamble, or a '<name>.root' sidecar.")
                return False
    label, (root_extra, _bad, drifts) = workable[0]

    for line_no, patch_file, old_start, block in added_tail_hunks(lines):
        target = target_path(patch_file, root_extra)
        if not os.path.isfile(target):
            continue
        have = read_lines(target)
        where, at, _matched = check_pre_image(patch_file, block, old_start, root_extra)
        if where not in ("exact", "drift"):
            continue
        if at - 1 + len(block) < len(have):
            print(f"FAIL {name}: {patch_file} hunk at patch line {line_no} ends on an added "
                  f"line while the file goes on past it (its pre-image sits at "
                  f"{at}-{at + len(block) - 1} of {len(have)} lines). git apply cannot anchor "
                  "the end of a hunk that finishes on a `+` line, so it refuses the whole "
                  "patch even though every context line is in the tree; GNU patch refuses "
                  "some of them too. Append the next real line of the file as a context "
                  "line and re-cut - nothing else needs to move.")
            return False

    ok_apply, detail = applies(path, root_extra)
    if not ok_apply:
        print(f"FAIL {name}: the context is in the tree at the {label} prefix but "
              f"git apply --check still refuses it: {detail}")
        return False

    note = ""
    if drifts:
        note = "; " + ", ".join(f"hunk at line {l} sits at {at} not {start}"
                                for l, _f, start, at in drifts)
    print(f"OK   {name}: applies at the {label} prefix, {len(files)} file(s) "
          f"declared and touched, every hunk's pre-image verbatim in the tree{note}")
    return True


BLOCK_HEADERS = ("Base-Commit:", "Base-Repo:", "Retargeted-From:", "Declared-Files:",
                 "Depends-On:", "Scope:")


def check_message(path):
    """Check a commit message this tool built, not the patch it was built from.

    The defect this exists for: a preamble inserted before the blank line that ends
    the Subject block gets swallowed into the subject by a parser that reads
    continuation lines until a blank line. 976cfd22 landed with its whole
    Declared-Files block as part of its subject line for exactly that reason, and no
    patch-side check could see it. So the built message is read here as text.
    """
    text = open(path, encoding="utf-8").read()
    lines = text.split("\n")
    subj = lines[0] if lines else ""
    problems = []
    if not subj.strip():
        problems.append("empty subject line")
    for h in BLOCK_HEADERS:
        if h in subj:
            problems.append("subject contains the block header %r" % h)
    if re.search(r"[A-Za-z][A-Za-z-]*:\s*$", subj):
        problems.append("subject ends in a colon-terminated block header")
    if len(subj) > 110:
        problems.append("subject is %d chars (limit 110)" % len(subj))
    if len(lines) < 2 or lines[1].strip():
        problems.append("no blank line between subject and body")
    if problems:
        print("MESSAGE FAIL %s: %s" % (os.path.basename(path), "; ".join(problems)))
        return False
    print("OK   message %s: subject is one line (%d chars), no block header in it, "
          "blank line before the body" % (os.path.basename(path), len(subj)))
    return True


SELF_TEST_BLOCK = """Base-Commit: 2222222222222222222222222222222222222222
Row: todo-SELFTEST
Declared-Files:
  a.txt
"""

SELF_TEST_PATCH = """From 1111111111111111111111111111111111111111 Mon Sep 17 00:00:00 2001
From: Self Test <self@test.invalid>
Subject: [PATCH] self test fixture

Body line that carries the finding.

{block}---
 a.txt | 1 +
 1 file changed, 1 insertion(+)

diff --git a/a.txt b/a.txt
index 0000000..1111111 100644
--- a/a.txt
+++ b/a.txt
@@ -1 +1 @@
-a
+b
"""


REF_SELFTEST_PATCH = """diff --git a/lib/decl.dart b/lib/decl.dart
--- a/lib/decl.dart
+++ b/lib/decl.dart
@@ -1,1 +1,1 @@
-int thing() => 1;
+int thing(int x) => 1;
"""

WRAPPED_ADDITIVE_SELFTEST_PATCH = """diff --git a/lib/decl.dart b/lib/decl.dart
--- a/lib/decl.dart
+++ b/lib/decl.dart
@@ -1,1 +1,2 @@
-int thing() => 1;
+int thing(
+    {int x = 0}) => 1;
"""

ADDITIVE_SELFTEST_PATCH = """diff --git a/lib/decl.dart b/lib/decl.dart
--- a/lib/decl.dart
+++ b/lib/decl.dart
@@ -1,1 +1,1 @@
-int thing() => 1;
+int thing({int x = 0}) => 1;
"""


def _selftest_tree(files):
    """A throwaway Dart package tree for the reference-scan fixtures."""
    root = tempfile.mkdtemp(prefix="vp-selftest-")
    for rel, text in files.items():
        full = os.path.join(root, rel)
        os.makedirs(os.path.dirname(full) or root, exist_ok=True)
        with open(full, "w", encoding="utf-8") as fh:
            fh.write(text)
    return root


def _selftest_visibility():
    """Three fixtures for the visibility narrowing, one verdict each.

    The pair that decides the narrowing is (a) against (b): the same reference,
    in a file that can see the declaration and in one that cannot. (c) is the
    one that proves the narrowing did not open the hole it exists to close - a
    barrel is a real path to the declaration, and a scan that only matched
    direct imports would call it invisible and let a break through.
    """
    ok = True
    base = {
        "pubspec.yaml": "name: demo\n",
        "lib/decl.dart": "int thing() => 1;\n",
    }
    calls = {"test/imports.dart": "import 'package:demo/decl.dart';\n\nint use() => thing();\n"}
    cases = [
        # The visibility pair: the same reference, in a file that can see the
        # declaration and in one that cannot. The patch changes a REQUIRED
        # parameter, so the visibility filter is the only thing deciding.
        ("a file that imports the declaring file",
         dict(calls), REF_SELFTEST_PATCH, False),
        ("a file that does not import it",
         {"test/unrelated.dart": "int thing() => 2;\n\nint use() => thing();\n"},
         REF_SELFTEST_PATCH, True),
        # The barrel: a real path to the declaration, which a scan matching only
        # direct imports would call invisible and let a break through.
        ("a file that reaches it through a barrel",
         {"lib/barrel.dart": "export 'decl.dart';\n",
          "test/barrel_imports.dart": "import 'package:demo/barrel.dart';\n\nint use() => thing();\n"},
         REF_SELFTEST_PATCH, False),
        # The additive-optional definition, both ways round.
        ("a signature that only adds an optional parameter, every reference a call",
         dict(calls), ADDITIVE_SELFTEST_PATCH, True),
        ("a signature that adds a required parameter",
         dict(calls), REF_SELFTEST_PATCH, False),
        # A wrapped signature: the parameter list is on the following lines, and
        # reading only the first line made it unparseable, which read as a change
        # no caller could be told apart from. This is 0021's shape.
        ("a wrapped signature that only adds an optional parameter",
         dict(calls), WRAPPED_ADDITIVE_SELFTEST_PATCH, True),
        # The tear-off: the call sites still compile, and the function's type moved.
        ("an optional parameter added with a bare tear-off surviving",
         {"test/imports.dart": "import 'package:demo/decl.dart';\n\nint use() => thing();\n"
                               "final tearOff = thing;\n"},
         ADDITIVE_SELFTEST_PATCH, False),
    ]
    for label, extra, patch, expect_pass in cases:
        files = dict(base)
        files.update(extra)
        root = _selftest_tree(files)
        cwd = os.getcwd()
        try:
            os.chdir(root)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                verdict = live_reference_check("selftest.dart", patch.split("\n"), {}, False)
        finally:
            os.chdir(cwd)
            shutil.rmtree(root, ignore_errors=True)
        got = "passed" if verdict else "refused"
        want = "passed" if expect_pass else "refused"
        if verdict != expect_pass:
            ok = False
            print(f"FAIL self-test: {label} was {got}, expected {want}")
        else:
            print(f"PASS self-test: {label} is {got}")
    return ok


def self_test():
    """Two fixtures, one verdict each, for the trailer-position check.

    The pair is the point: a check that only ever sees the bad shape cannot tell
    a refusal from a check that refuses everything, and a check that only sees
    the good shape is the one that was already here. The good fixture is a patch
    this check must leave alone; the bad one is the same patch with the same
    block moved under the separator, which is what four patches did on
    2026-12-10.
    """
    ok = True
    good = SELF_TEST_PATCH.format(block=SELF_TEST_BLOCK).splitlines()
    bad_lines = SELF_TEST_PATCH.format(block="").splitlines()
    sep = bad_lines.index("---")
    bad = bad_lines[:sep + 1] + SELF_TEST_BLOCK.splitlines() + bad_lines[sep + 1:]

    good_hits = trailer_position(good)
    if good_hits:
        ok = False
        print(f"FAIL self-test: the block ABOVE '---' was reported as dropped "
              f"({good_hits}). A check that refuses a correct patch is the failure "
              "mode this fixture exists for.")
    else:
        print("PASS self-test: block above '---' is not reported")

    bad_hits = trailer_position(bad)
    keys = sorted(key for _, key in bad_hits)
    if keys != ["Base-Commit", "Declared-Files", "Row"]:
        ok = False
        print(f"FAIL self-test: the block BELOW '---' produced {bad_hits or 'no hits'}, "
              "expected Base-Commit, Declared-Files and Row with their line numbers.")
    elif any(n <= sep + 1 for n, _ in bad_hits):
        ok = False
        print(f"FAIL self-test: a hit was reported above the separator (sep line {sep + 1}): "
              f"{bad_hits}")
    else:
        print(f"PASS self-test: block below '---' is reported at line(s) "
              f"{', '.join(str(n) for n, _ in bad_hits)}")

    if not _selftest_visibility():
        ok = False
    return 0 if ok else 1


def main(argv):
    check_self_age()
    if len(argv) < 2:
        print("usage: verify_patch.py PATCH [PATCH...] | --message MSGFILE... | --self-test", file=sys.stderr)
        return 2
    args = argv[1:]
    if "--message" in args:
        rest = [x for x in args if x != "--message"]
        # A patch path passed alongside --message used to be checked AS a message,
        # which meant the patch check was silently skipped. A guard that skips
        # silently is worse than one that refuses.
        if any(x.endswith((".patch", ".diff")) for x in rest):
            print("FAIL: --message and a patch path were given in one command. They are "
                  "separate checks and one silently replaced the other; run them as two "
                  "commands: `verify_patch.py PATCH` and `verify_patch.py --message MSGFILE`.",
                  file=sys.stderr)
            return 2
        return 0 if all(check_message(m) for m in rest) else 1
    if "--self-test" in args:
        return self_test()
    if "--triage" in args:
        for a in [x for x in args if x != "--triage"]:
            triage(a)
        return 0
    allow = "--allow-stale-base" in args
    args = [a for a in args if a != "--allow-stale-base"]
    allow_refs = "--allow-live-references" in args
    args = [a for a in args if a != "--allow-live-references"]
    earlier = {}
    results = []
    print(f"read against {tree_label()}")
    for p in args:
        ok = verify(p, allow, allow_refs, earlier)
        results.append(ok)
        if ok:
            earlier[os.path.basename(p)] = {patch_key(f) for f in diff_files(read_lines(p))}
    shape_failures = [p for p, ok in zip(args, results)
                      if not ok and os.path.basename(p) not in ALREADY_APPLIED]
    if not all(results):
        # An already-applied patch is a refusal with its own answer, not a shape
        # problem, so the shape hint would be noise there. The exit code stays 1
        # either way: refusal is refusal.
        if shape_failures:
            print("HINT see scripts/patch-shape.md for the preamble a patch must carry and "
                  "the one command that fetches the base a lane has to cut against.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
