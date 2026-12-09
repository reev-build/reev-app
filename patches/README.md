# patches/

Park a patch here when it has to be read before it lands. Nothing in CI reads
this directory.

## Which ref lands, and where to cut from

- One landing ref: `refs/heads/batch-rb2` in `reev-build/reev-app`. Everything
  lands there and nowhere else.
- `main` in `ahmedabdo29cc-otlobx/reev-app` mirrors the last green tip. It
  fast-forwards only, and it is never a cutting base.
- Every other ref is scratch and never lands: `precheck-*`, `batch-*`, `queue*`,
  and every lane branch.
- Cut at the current `batch-rb2` tip, read from `ls-remote` at cutting time -
  never from memory, and never from another branch. Fetch the landing ref before
  cutting, not only before pushing: a clone shows a lane its own history, and an
  old commit on the landing branch looks exactly like a branch tip from inside
  one.
- If you cut anywhere else, say so in the patch preamble. A base that is not the
  tip is the one thing that cannot be read off the patch when the context happens
  to fit.

A base behind the tip comes back for a re-cut rather than a merge. A re-cut is
one command for the lane and a review for nobody; a merge is a review for
everybody, and a thing that cannot be reconstructed later.

## How a patch is placed

1. **Match the digest the sender gave you.** If it does not match, stop: you are
   not placing what they verified.

       sha256sum change.patch

2. **Apply-check it against the commit you are placing it on**, in a clean
   worktree. `git apply --check` writes nothing; it only reports.

       git worktree add --detach /tmp/wt-place <base-sha>
       cd /tmp/wt-place && git apply --check /downloads/change.patch

   A failure names the file and the hunk. Report it to whoever cut the patch.
   Do not resolve it by hand unless they ask you to, and never skip a hunk.

   Then run the checker in the same worktree, at the same base:

       python3 scripts/verify_patch.py /downloads/change.patch

   It reads the patch's `Base-Commit:` and `Declared-Files:` block, refuses a
   patch that declares fewer files than it touches or touches a file it did not
   declare, and requires every hunk's pre-image to be verbatim in the tree. It
   runs because a person runs it. Nothing in CI does: the job that used to try
   was retired for passing on an empty directory, so an unchecked patch is a
   patch nobody ran the checker on, not a patch that passed it.

3. **Apply it with `git am`**, which keeps the author and the commit message:

       git am /downloads/change.patch

   If `git am` stops, `git am --abort` restores the tree. Do not hand-resolve a
   conflict and do not push the partial state.

4. **The commit carries the row it closes** as a trailer line:

       Row: todo-01M9...

   If the patch arrived without one and the row is known, add it to your own
   unpushed commit (`git commit --amend --no-edit --trailer "Row: todo-..."`).
   Never rewrite a message that arrived with the patch.

5. **Regenerate what the change touches** and require `git status` to be empty
   afterwards. For l10n that is `tool/l10n_regen.sh`, which is the only command
   that regenerates all four parts.

6. **Push by sha, never by branch name**, then wait for `linux-gates` on that
   sha. A push starts its own run, so do not push again until it concludes.

## What used to be here, and why it is not

A `patch-guard` job in `linux-gates` used to check patches parked in this
directory. The job was retired on 2026-12-09 on a measurement: this directory
held nothing but this README, so the job exited through its "no patches parked"
branch and passed by having nothing to check, while lane patches reached CI as
commits. A self-test for a tool nothing invokes is a green check on something
that cannot affect the tree.

The checker itself was never the problem, and it is still the tool the placer
runs by hand before every placement. It lives in the tree at
`scripts/verify_patch.py`, with its self-test beside it at
`scripts/verify_patch_selftest.sh`. It is in step 2 above because that is where
it is run, and nowhere else: a reader who meets "the checker was deleted" in the
history and this paragraph should come away knowing there are two copies of that
story - a retired job and a live tool - rather than that one of them is a lie.
