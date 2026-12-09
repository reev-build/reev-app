# The shape a patch has to arrive in

These are the rules a patch has to satisfy to be placeable on this tree. They
were written for `scripts/verify_patch.py`, which checked them automatically from
2026-12 to 2026-12-09 and was then deleted with the `patch-guard` job: the job
passed by having nothing to check, and the checker required a `Base-Commit:` line
and a `Declared-Files:` block that no patch we ship carries, so it would have
refused every one of them. The rules are still true and still what a bad patch
gets caught by; the commands below are the ones we actually run.

## Preamble, above the first diff header

    From <40-hex> Mon Sep 17 00:00:00 2001
    From: Your Name <you@example.com>
    Subject: one line, no block header, no trailing colon

`From` comes first. A preamble written above the `From` line is read by `git am`
as part of the subject, so the commit message lands as junk. Cut with
`git format-patch` or `git commit` and you get this for free; a hand-assembled
patch is where it goes wrong.

## Fetching the base you cut against

A lane box usually cannot fetch, so it cuts against whatever it happens to have
and names a sha nobody else has. Say which sha you cut against in the patch, even
though nothing enforces it now, because the person placing it needs to know
whether the base is the tip:

    git fetch --depth=200 origin <base-sha> && git checkout -q FETCH_HEAD

In a shallow clone without the fetch, name the nearest upstream commit the stack
sits on. The pre-image check reads the tree, not the base, so a patch cut from a
local stack can still apply cleanly - which is exactly why a stale base is worth
saying out loud: it can apply and still revert work that landed after the base.

## What the rules are, in the order they bite

1. **No skeleton placeholders.** A patch cut against a skeleton tree carries the
   skeleton's stand-in lines (for example `// (unseen 1234)`) inside hunk context.
   Those lines pass on the skeleton and fail on the real tree. Read the context
   lines of every hunk before you apply.
2. **A declared file set.** The patch should say which files it touches. The set
   is what you compare with the diff headers, so a patch cannot quietly carry a
   fifth file:

       git apply --numstat /downloads/change.patch

   Compare that list against what the sender said the patch does. A file nobody
   mentioned is a question for the sender, not a detail.
3. **Binary files.** An image has to travel in a `GIT binary patch` section, cut
   with `git diff --binary`. An image sent as a text hunk applies and lands bytes
   that are not the image, so the next golden run fails on a master nobody can
   read.
4. **The real tree.** Every hunk's pre-image (its context and removed lines) must
   appear verbatim and contiguously in the target file, under one path root: our
   diffs arrive rooted at the repo root (`a/app/lib/...`) or at `backend/`
   (`a/crates/reev-agent-models/...`). `git apply --check` is the confirmation:

       git apply --check /downloads/change.patch

If a hunk's pre-image is another patch's post-image, check 4 fails. Apply them in
order and run the check again; the order is part of what the sender tells you.

## Commands

    sha256sum /downloads/change.patch                  # match the sender's digest
    git apply --numstat /downloads/change.patch        # the file set and its size
    git apply --check /downloads/change.patch          # place-ability, writes nothing
    git am /downloads/change.patch                     # place it, keeping author and message
    git am --abort                                     # undo a stopped `git am`
