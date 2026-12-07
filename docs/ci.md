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
