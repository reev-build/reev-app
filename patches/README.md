# patches/

Park a patch here when it has to be checked by CI before it lands.

`scripts/verify_patch.py` is the landing check. The `patch-guard` job in
`linux-gates` runs it over every `*.patch` in this directory on each push, after
self-testing the checker itself.

What it enforces, in order:

0. **A declared base, and it has to be the head.** The patch says which commit it
   was cut against, in a `Base-Commit:` line in its preamble or a `<patch>.base`
   sidecar. If that commit is not the current head, the patch is refused: a patch
   cut against a stale base can pass its own hunks and still revert work that
   landed after the base. `--allow-stale-base` is for a patch already in flight,
   and it warns instead of refusing while still checking every hunk.

1. **No skeleton placeholders.** A patch cut against a skeleton tree carries the
   skeleton's stand-in lines (for example `// (unseen 1234)`) inside hunk
   context. Those lines pass on the skeleton and fail on the real tree, so the
   patch is refused here, with line numbers only and never the line itself.
2. **A declared file set.** The patch has to say which files it touches: a
   `Declared-Files:` block in its preamble, or a `<patch>.files` sidecar next to
   it, one path per line. That set is compared with the diff headers, so a patch
   cannot quietly carry a fifth file.

   ```
   Declared-Files:
   crates/reev-agent-models/src/live.rs
   Base-Commit: 54e1db7

   diff --git a/crates/reev-agent-models/src/live.rs ...
   ```
3. **The real tree.** Every hunk's pre-image (its context and removed lines) must
   appear verbatim and contiguously in the target file, under exactly one path
   root: our diffs arrive rooted at the repo root (`a/app/lib/...`) or at
   `backend/` (`a/crates/reev-agent-models/...`). The check names the hunk that
   is wrong, which `git apply` does not; `git apply --check` then has to pass as
   the confirmation.

Run it before landing anything:

    python3 scripts/verify_patch.py path/to/change.patch
