# gix (gitoxide) evaluation for the checkpoint path
Prototype: docs/gix-eval (standalone crate, not in the workspace). gix 0.91, features index, excludes, blob-diff, sha1, no defaults.
- Equivalence: tree oid equals `git add -A` + `write-tree` (clean, dirty, subdir scope, unborn repo). diff_trees matches `git diff-tree`.
- Android: aarch64-linux-android cross-build OK, needs rustc >= 1.95 (stable). All LOAD segments 0x4000 aligned. Stripped .so with capture+diff+blob: 2.5 MB (gix + ~150 crates).
- Host speed, 20k files: gix 476 ms cold, 93 ms warm; git CLI 113 ms. No stat-cache reuse yet, every file is hashed.
- Gaps: no rename detection, no status, no racy-git handling.
- Recommendation: TreeBackend trait (gix -> manifest fallback) in reev-snapshots; not wired yet. Host timings only.
