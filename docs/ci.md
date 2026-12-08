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
line-number table (`app/test/support/host_channels.dart`), the method census in
`backend/crates/reev-protocol/src/services/mod.rs`, and any golden the surface draws. One registry
entry has needed all three in a single evening.

Any commit that adds or removes lines in a file the host-channel table cites - `services/mod.rs`,
`reev-android/src/lib.rs`, `reev-extensions/src/rpc.rs`, anything under `backend/crates/` the
generator reads - carries the regeneration of `app/test/support/host_channels.dart` in the same
commit: `python3 app/tool/gen_host_channels.py . app/test/support/host_channels.dart`. The citations
are line numbers, so an unrelated edit moves them, and the drift test only finds it in the twenty-five
minute dart-app job.
