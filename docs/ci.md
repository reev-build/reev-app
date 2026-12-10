# CI notes

Three things about how this repo's CI behaves, each of which has cost someone a run.

- `linux-gates` runs with `cancel-in-progress: true` on every push to `batch-rb2`, so only the last
  push's run counts. A push during a run cancels that run.
- The two re-record workflows (`.github/workflows/db-profile-goldens.yml`,
  `.github/workflows/goldens.yml`) trigger on a push touching their own file, re-render on the runner
  and commit back to `batch-rb2`. That commit is a push, so a re-record started mid-run kills the run
  rather than adding to it.
- A standing rule placed in either workflow's header therefore arms that trigger: the natural place to
  write "re-record goldens when you change pixels" is the file that re-records goldens, and editing it
  is itself a push to `batch-rb2`.

A commit that adds a registered surface carries everything derived from it, in the same commit: the
host-channel table (`app/test/support/host_channels.dart`), the method census in
`backend/crates/reev-protocol/src/services/mod.rs`, and any golden the surface draws. One registry
entry has needed all three in a single evening.

Any commit that adds or removes a host channel - a new `FnChannel::new(...)`, a new `impl Service`, an
entry in `register_settings`'s list - carries the regeneration of `app/test/support/host_channels.dart`
in the same commit: `python3 app/tool/gen_host_channels.py . app/test/support/host_channels.dart`. A
commit that only adds or removes lines above a cited site does not: a citation is an anchor
(`path in <item> :: <normalised deciding line>`, no line numbers), so a shift leaves the table
byte-identical and the drift test green. Changing the code a citation names does move it, which is
the point: that is the edit that can change a channel's params shape, and the drift test then names
the channel rather than the file.

## Before a lane says a change is ready: `tool/prepush_checks.sh`

The Flutter and cargo suites are not the whole gate. `linux-gates` also runs ten python and shell
checks over the tree, and every one of them reads files a change can touch without any test going
near it. Run them in one command:

    tool/prepush_checks.sh          # all ten, summary at the end, ~14s measured 2026-12-10
    REFERENCE_ROOT=/tmp/refpin tool/prepush_checks.sh   # also checks the reference side

It runs all ten even after one fails, prints each one with the gate job that owns it, and names the
failures at the end. A failing check prints the same message its gate job would, so a local red and a
CI red read the same way.

Why it exists: twice in one night a lane's local run was a strict subset of the gate, and both times
the missing piece was a script that reads the files the change touched. On 2026-12-09 a guard compiled
none of `lib/`. On 2026-12-10 a lane added a settings section, ran the suites, `check_i18n.py`,
`reference_screens.py` and `tool/l10n_regen.sh`, pushed, and linux-gates run 48443497600 reded
`frontend-coverage` on `scripts/frontend_surfaces.py` - the script that derives the visible-section
count from the enum the change edited. Both times the check existed and both times nobody had a
reason to know it owned that number. This file is the reason.

Two of the ten are about the toolchain rather than the tree, and both are reds, not warnings,
because on the wrong one the script stops reproducing the gate's answer and starts reproducing this
box's. `toolchain_pin` reds when flutter is missing or is not 3.50.2. The l10n check reds when the
regeneration rewrote nothing - a generator that does nothing and a generator that agrees both leave
no diff, and only one of them is an answer.

Two rules that keep it useful. A check that is slow enough to make running all nine painful is
information about the check, not a reason to leave it out. And a red here is fixed in the tree, never
by relaxing the check.
