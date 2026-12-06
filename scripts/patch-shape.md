# The shape a patch has to arrive in

`verify_patch.py` refuses a patch that does not carry this. The refusals below are
what you get, and each one names the thing to fix rather than asking you to guess.

## Preamble, above the first diff header

    From <40-hex> Mon Sep 17 00:00:00 2001
    From: Your Name <you@example.com>
    Subject: one line, no block header, no trailing colon

    Base-Commit: <the upstream sha you cut against>
    Declared-Files: <one path per line, or comma-separated on the header line>
    Note: what the patch does, one line

`From` comes first. A preamble written above the `From` line is read by `git am` as
part of the subject, so the commit message lands as junk - that is what
`verify_patch.py --message` exists to catch.

`Declared-Files` must match the diff headers exactly. A file the patch touches and
does not declare is a refusal; so is a file it declares and does not touch. A count
in parentheses after the header (`Declared-Files (2):`) is checked against the block.

## Fetching the base you cut against

A lane box usually cannot fetch, so it cuts against whatever it happens to have and
declares a sha nobody else has. `Base-Commit` must be a commit that exists upstream.

    git fetch --depth=200 origin <base-sha> && git checkout -q FETCH_HEAD

Then cut, then declare that sha. In a shallow clone without the fetch, declare the
nearest upstream commit the stack sits on - the pre-image check reads the tree, not
the base, so a patch cut from a local stack still passes the content checks.

## What the checks are, in the order they run

1. Skeleton placeholders - a patch cut against a skeleton carries its stand-in lines
   in hunk context. Refused with line numbers, never the line.
2. Declared file set - compared with the diff headers, both directions.
3. Binary files - an image has to travel in a `GIT binary patch` section.
4. The real tree - `git apply --check` under one path root, then every hunk's
   pre-image verbatim and contiguous.

If a hunk's pre-image is another patch's post-image, check 4 refuses - and the
refusal carries a `HINT` line naming the patch in this batch that touched the file.
Apply them in order and run the check again. The refusal is the same either way; the
hint is what tells you which kind it was.

## Commands

    python3 scripts/verify_patch.py PATCH [PATCH...]     # place-ability
    python3 scripts/verify_patch.py --triage PATCH       # per-hunk diagnosis
    python3 scripts/verify_patch.py --message MSGFILE    # the built commit message
    scripts/verify_patch_selftest.sh                     # the guard against itself
