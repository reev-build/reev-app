# patches/

Park a patch here when it has to be read before it lands. Nothing in CI reads
this directory.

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

`scripts/verify_patch.py` and a `patch-guard` job in `linux-gates` used to check
patches parked in this directory. The job was retired on 2026-12-09 on a
measurement: this directory held nothing but this README, so the job exited
through its "no patches parked" branch and passed by having nothing to check,
while lane patches reached CI as commits. The checker required a `Base-Commit:`
line and a `Declared-Files:` block that no patch we ship carries, so it would
have refused every one of them at its first check - the documented procedure and
the real one had diverged that far.

Both were deleted rather than restored. A self-test for a tool nothing invokes is
a green check on something that cannot affect the tree, and the placement that
actually happens is the six steps above.
