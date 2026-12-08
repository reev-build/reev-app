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
