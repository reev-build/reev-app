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

   What that check is worth, on a patch that looked like two files and was
   three: a `git add -A` in a worktree that still held a stray copy of a doc
   swept it into a cut, and the checker refused it for touching that doc without
   declaring it. The diff was small and otherwise correct, and no one reading it
   would have caught the third file in a glance. That is the case for running the
   check rather than eyeballing the patch.

   A test result is a claim about a binary and about a count, and it needs three
   things, not one: the exit code is 0, the run's own log shows it compiled the
   tree it claims to have tested, and the number of tests that ran is the number
   you expected. `cargo test <filter>` exits 0 when the filter matches nothing, so
   "exit 0" beside "0 tests run" reads exactly like a green - which is how a run
   that executed nothing gets reported as a pass.
   An evidence line names the tests it ran, not the filter it used. A filter that
   matches nothing is the easy case above; the hard case is a filter that matches
   the wrong tests. `cargo test --lib trim` matched four older trim tests and a
   plain-footer test while the test just written was named
   `a_clipped_long_line_is_named_in_the_footer`, which contains no `trim` - so a
   line reporting "5 passed" was true about a filter and silent about the
   assertion that had executed zero times. Name them: "cargo test --lib clipped:
   1 passed (a_clipped_long_line_is_named_in_the_footer)". A reader can check a
   name against the file; nobody can check a count against a filter they cannot
   see.
   The two toolchains fail differently. Cargo: a killed rustc exits
   101 and prints `(signal: 9, SIGKILL: kill)`, and cargo does not run tests after
   a failed compile, so checking the code or grepping the log cannot produce a
   stale green. Flutter: a killed child returns no exit code at all - flutter_tools
   simply stops returning - so wrap the run in a timeout, where 124 means it never
   finished, and count the files that actually loaded against the number the shard
   listed, because a run killed during compilation can exit 0 having never reached
   the later files. Never run `target/debug/deps/<binary>` or a `.dill` by hand to
   get a result: that is the one path to a stale green.

   A local suite that times out is not a suite hang, and the gate log settles it
   in one look. The dart-packages step runs whole packages -
   `for d in packages/*; do (cd "$d" && timeout "$ceiling" flutter test --no-pub
   -j 1); done`, with only reev_pdf_preview skipped - so a real hang cannot pass
   silently: the job reports KILLED with no summary line, which is a red. A local
   run that sits at 0.7% CPU having written nothing is the first `flutter test`
   in that package compiling the harness on a cold box, and it was diagnosed as a
   possible deadlock anyway while the last green gate already had that file
   passing. Before a local timeout becomes a defect claim, read the gate log for
   that file and that sha; if it ran and passed there, the timeout is the lane's
   toolchain and belongs nowhere near the app. The log proves the file ran and
   passed, not how long it took - the package's per-file timestamps land in the
   same second.

   An empty result is a question about the reader, not an answer about the
   thing. `Declared-Files` may be a multi-line list, the label on its own line
   with the paths indented underneath, and a parser that reads only the
   same-line remainder reports zero files for a patch that declared eleven. The
   verdict that follows is about the parser, and it nearly sent a good patch
   back on 2026-12-09. The shape is not specific to trailers: a tool that does
   not return a field hands back nothing, and nothing written down as a value
   erases the real one; a summary that says an approval exists when no message
   does. Before an empty result becomes a finding, read the thing that owns the
   value.

   An absence is a claim about a container, and it needs the container as its
   evidence. Before an empty result becomes a finding, name what you searched and
   list its contents by name. A lane was told to read TaskInteractionBadge.tsx and
   reported it absent - not in /downloads, no .tsx anywhere in the repo - and it
   was in the reference tree the whole time, at
   packages/ui/src/TaskInteractionBadge.tsx. The search had answered a narrower
   question than the one asked, and its answer read as a finding about the
   reference. A missing reference file carries the same burden as any other claim
   about the reference: which container, and what it holds by name.

   The parser above is the same failure in a smaller frame, and it is worth
   knowing because git does it to you: its trailer parser reads a `Row:` line
   that a `Declared-Files:` block follows as no trailer at all, so a scan for
   missing Row lines counted 22 of 107 commits on 2026-12-10 where grepping the
   body gives 8.

   A field the app does not read is not a dead field. The app is one reader of
   a payload; the wire encoder, the client and the tests read it too, and a
   field can be the only thing keeping a fix alive. A step's `contextWindow` is
   read by no app code, and deleting it would have deleted the stop-reason fix
   that pins that payload to the live window, which a test guards. It was
   called dead three times on 2026-12-09 and was load-bearing every time.
   Before a field is deleted, check the wire and the tests that read it, not
   the app's call sites alone.

   A golden re-cut states every band it absorbed, measured, or it does not
   land. A re-cut image can carry more than the change that prompted it: if a
   row left the surface since the master was cut, the new image silently
   includes that shift as well, and a message that describes only the change
   in front of it leaves the second band unaccounted for. Name each band with
   its measured extent and the reason, so the picture and the message can be
   checked against each other. In `db_profile_ar_dark_390.png` the retention
   row leaving moved 658 pixels across rows 66-87 in 8821249e, and the switch
   default moving moved 218 pixels across rows 66-72 in f599d56d, one band
   each, measured band against band.

3. **Apply it with `git am`**, which keeps the author and the commit message:

       git am /downloads/change.patch

   If `git am` stops, `git am --abort` restores the tree. Do not hand-resolve a
   conflict and do not push the partial state.

   A patch-id mismatch on a patch that carries a binary is expected, and it is not
   evidence of a different change. The patch file holds the image as a literal
   block and the commit holds git's binary delta, and patch-id hashes that text,
   so the two disagree on a correct placement: one patch-id read d3025f17 against
   the landed 0757f2d0 with an identical file set and diffstat. On a
   binary-carrying patch the comparison that means something is the file list and
   the diffstat.

   A cut is not landed until a sha is readable from the repo, and "with the
   placer" is not a state. Two cuts - e683894d and 0893e881 - were believed landed
   for two days and existed nowhere: 422 from both repos, and absent from a full
   clone of the gate repo with every ref fetched. A queue accepting a patch is not
   the patch landing; `git log` on the landing ref is.

   The same rule governs a sha written into a commit body or a doc: it has to be
   readable from a repo. Two sentences had to be re-cut because they cited
   24e76983 and e86bd59f, lane-local commits that nobody reading the repo could
   check. Cite a path and a line at the base the patch names, or cite a pushed
   sha; anything else is a claim the reader cannot verify.

   A doc commit's citations must be true at its own commit, which decides the
   order a doc patch goes in: before the code that moves the lines it cites, not
   after. A paragraph describing a fix that has not landed reads as documentation
   of the tree and is not, and nothing in the text lets the next reader tell the
   difference.

4. **The commit carries the row it closes** as a trailer line:

       Row: todo-01M9...

   If the patch arrived without one and the row is known, add it to your own
   unpushed commit (`git commit --amend --no-edit --trailer "Row: todo-..."`).
   Never rewrite a message that arrived with the patch.

   A commit that genuinely closes no row says so: `Row: none (re-cut of <sha>)`.
   A re-cut that is fixing a golden for some row's change names that row, because
   most have one. An absent line and a line saying none are different claims, and
   only the second is checkable.

   Historical, and not to be re-cut for a trailer: cd43de62, ecc380e7, 850a7ba0,
   6418dc97, dfdf4e1e and f7df9231 landed on 2026-12-09 after this rule was
   written and carry no Row line, and the two golden re-cuts on 2026-12-10,
   e37f36e3 and ae23abe4, landed before the `Row: none` form existed. All of them
   are on main and stay there.

5. **Regenerate what the change touches** and require `git status` to be empty
   afterwards. For l10n that is `tool/l10n_regen.sh`, which is the only command
   that regenerates all four parts.

6. **Push by sha, never by branch name**, then wait for `linux-gates` on that
   sha. A push starts its own run, so do not push again until it concludes.

   Pushing a sha pushes every commit between the remote tip and it, which is not
   the same thing as pushing the commit you meant. On 2026-12-10 a commit was
   kept locally on top of the tip for review before it landed - the gradle
   `checkJniLibsFresh` task - and a one-line fix was then built on top of it and
   pushed by sha. The range was `tip..fix`, so the unproven guard went to
   `batch-rb2` ahead of its proof, and the run that started became the first
   Gradle ever to compile it. A local commit kept for review is not part of the
   next push, but it is part of the next push's range. Read the range before the
   push - `git log --oneline <remote-tip>..<sha>` - because `git push` prints it
   only after it has moved it.

   A range can also start a workflow you did not ask for, on the branch you are
   proving on. `regenerate-goldens` (`.github/workflows/goldens.yml`) fires on any
   push to `wip-stack` whose range touches `goldens.trigger`, and its last step
   commits the re-cut goldens and runs `git push HEAD:wip-stack`. On 2026-12-10 a
   proof push to `wip-stack` fast-forwarded the branch from an old head, so the
   range carried 1529 commits and one of them touched the marker: the goldens job
   started beside the proof run, and since `linux-gates` cancels in progress per
   ref it would have moved the head and rewritten goldens under the run that was
   reading them. The fix is to read what the range touches before the push, and
   cancel that run (or push a range that does not touch the marker) - a proof run
   overwritten mid-flight proves nothing about either head.

   The third instance of that shape, from the same night, is worth more than the
   push range: a guard that scans text proves nothing about whether the tree
   builds. `row_target_is_built_once_test.dart` imports only `dart:io` and
   `flutter_test`, so it compiles none of `lib/`, and it stayed green while a
   change deleted the `rowTarget` definition that four call sites in
   `session_screen.dart` still used - the file no longer compiled and the guard
   could not see it. Only the app suite caught that. A text scan is a check on
   the shape of the source, never on the source; when a change moves or deletes
   the thing a scan looks for, the proof is the suite that compiles it, not the
   scan.

## Compile it before you export it

Until 2026-12-09 every Rust change in this repo reached CI as its first-ever
compile, so the gate was the first compiler for every one of them. That was not a
lane being careless: a rule that says "compile first" without saying "you can" is
one more thing to fail at. You can.

- Work from `backend/`, which is the cargo workspace root, not the repo root.
  Inside it, rustup selects the pinned compiler from `backend/rust-toolchain.toml`.
  Outside it the default may be a different version, so run the check from
  `backend/` or set the toolchain explicitly.
- Find out what you have before installing anything: `cargo --version` inside
  `backend/`. If there is no toolchain, rustup with the minimal profile takes
  under a minute and picks the pin up on its own.
- Then `cargo check --locked --tests -p <the crates you touched>`, with the
  feature arrangement CI uses. `--tests` is not optional: the error that got
  through was inside a `#[cfg(test)]` module, at `workflow_amend.rs:1379`.
- Set `CARGO_TARGET_DIR` once and reuse it. Cold is minutes on one core - 5m26s
  for `-p reev-agent-tools --features quickjs,auth` on a single-core box - and
  warm is under a minute. That difference is a lane's whole budget. Start a cold
  check detached with `setsid nohup` and poll it; one run outlives a two-minute
  call.
- `cargo check` does not link and does not run. It buys "compiles against the
  tip", which is more than nothing and less than "works". Run the touched
  package's tests for the behaviour, and say in the patch preamble which of the
  two you ran. "Check clean, tests not run" is honest and placeable; saying
  nothing is what gets trusted for the wrong reason.
- On a one-core box the failure mode is slow rather than absent, and a build
  killed early means the test you ran used a stale binary. A lane nearly reported
  a fix that was not in the binary yet and caught it only because the output
  still carried the old marker. That is the `-3` problem in different clothes -
  the check ran, against the wrong tree - so this rule and the re-cut rule above
  are the same rule.

## A pushed sha with no run on it is not gated

A rerun holds the concurrency group, and a newer push does not supersede it - the
newer push is the one that gets cancelled. So this can happen, and did on
2026-12-09:

- the branch is at the sha you pushed, and `ls-remote` agrees with you;
- the push printed `old..new  sha -> batch-rb2`, no error anywhere;
- there are zero runs on that sha. The run that would have judged it was
  cancelled a second after it was created, by a rerun of an older sha that was
  still in flight.

Nothing in the push output distinguishes that from a verified tip. Before you
report any sha as gated, confirm a run exists on that exact sha, by workflow name,
and that its conclusion is not `cancelled`. When a rerun has been overtaken by a
newer tip, cancel it before pushing, not after: cancelling the stale run frees the
group, and the push then gets its own run.

Cancelling frees the group only once the job inside the cancelled run has stopped
executing. Measured on 2026-12-09: a cancel was accepted with `202` while
`dart-packages` was still running, the run stayed `in_progress`, and the next
push's run sat `pending` with no jobs started behind it. So a cancel stops a wrong
verdict from being reported; it does not start the next run sooner. Expect the
next run to wait for whichever job was executing at the moment of the cancel, and
choose that moment accordingly - cancelling during a long job buys a queued
successor and nothing else.

A cancelled run is not a verdict, in either direction. It does not say the sha is
bad and it does not say the red before it was spurious; it says nothing ran.

## What a red proves, and what it does not

Five rules earned on 2026-12-09 and 2026-12-10, each by a lane or a parent
believing the opposite and being corrected by the run itself.

- **The job name is not the test.** A red in `dart-packages` is expected when
  that run's own artifact shows the intended change and nothing else, and it is
  a real failure when the artifact shows anything nobody intended. On
  2026-12-10 the settings nav gained a row and 30 masters moved; every one of
  the 30 was diffed against the run's `golden-failures-packages` artifact and
  the changed pixels sat in the nav column and nowhere else. The same red
  arrives for both cases, so the artifact is what decides.
- **An assertion may be edited when its own failure shows the new value is
  correct** and the change under it is the intended change. It may never be
  edited so a wrong behaviour stops being visible. When a census file carries
  several constants, assert all of them and report every mismatch in one
  failure, rather than the first.
- **A run that executes zero tests is its own outcome.** It is not a pass and
  not a fail: it says nothing ran. Read the executed count out of the run, not
  the job's colour.
- **A generator that does nothing and a generator that agrees both leave no
  diff.** A stub `flutter` on PATH made `gen-l10n` a no-op and the drift check
  passed on a stale tree. The check now requires a file under the gen
  directories to be newer than the run that started it.
- **Prove a guard before trusting it**: run the mutation and watch it refuse. A
  guard nobody has seen fail is a guess about what it covers.

## Every guard the gate runs, in one command

`tool/prepush_checks.sh` runs every python and shell check `linux-gates` runs
over a change, and names the failures at the end. It exists because twice in one
night a lane's local run was a strict subset of the gate's and the missing piece
was a script that reads the files the change touched - once a guard that
compiled nothing, once `scripts/frontend_surfaces.py`, which derives the
visible-section count from the enum a section change edits.

Run it on the committed tree, not on a dirty one: the l10n comparison reads
`git diff`, so an uncommitted regeneration reports itself as drift.

Three rules it cannot check for you:

- **The composed head must compile before a gate is dispatched.** The gate
  judges a sha; a sha that does not build spends a full run to say so.
- **Never push while a `linux-gates` run on `batch-rb2` is in flight**, and give
  every run number with its repo and its ref. A verdict stays attached to the
  commit it judged.
- **Gate the tip, never an intermediate commit.** `main` can only ever point at
  the tip, so a verdict on anything else is a verdict nothing will use. On
  2026-12-10 two checker commits were queued behind one another and the first
  was about to be gated on its own; the second contains the first, so the tip's
  run judges both trees that matter and the intermediate's run would have bought
  a green that reads like progress and decides nothing. The cost is the same
  either way, which is why the mistake is easy: it looks like more care and it
  is less.

`package_smoke` among the checks above is a smoke, not a suite: it runs the first 110
seconds of each package the change touches and reports PARTIAL with the count
when one does not finish, which is most of them - four packages took 8m49s on
2026-12-10. It was called `package_suites` and went green while no package
finished, which is a name promising a verdict its exit code does not carry. The
budget is deliberately not raised: prepush holds the fast signal, the gate holds
the verdict.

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
