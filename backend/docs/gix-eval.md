# gix (gitoxide) evaluation for the checkpoint path
Prototype: docs/gix-eval (standalone crate, not in the workspace). gix 0.91, features index, excludes, blob-diff, sha1, no defaults.
- Equivalence: tree oid equals `git add -A` + `write-tree` (clean, dirty, subdir scope, unborn repo). diff_trees matches `git diff-tree`.
- Android: aarch64-linux-android cross-build OK, needs rustc >= 1.95 (stable). All LOAD segments 0x4000 aligned. Stripped .so with capture+diff+blob: 2.5 MB (gix + ~150 crates).
- Host speed, 20k files: gix 476 ms cold, 93 ms warm; git CLI 113 ms. No stat-cache reuse yet, every file is hashed.
- Gaps: no rename detection, no status, no racy-git handling.
- Recommendation: TreeBackend trait (gix -> manifest fallback) in reev-snapshots; not wired yet. Host timings only.

## Integration (s1l)
- reev-snapshots feature `gix` (off by default; default build still works on the pinned rustc 1.90.0). **Feature `gix` needs rustc >= 1.95** (gix 0.91 MSRV). CI/integrator must pin stable >= 1.95 for Android builds with it, and add the aarch64-linux-android target to that toolchain.
- Backend order inside gitx.rs: gix (feature) -> git CLI -> manifest (review.rs, no git repo). Each gix call falls back to the CLI on error.
- crates/reev-snapshots/src/gixb.rs: detect, head, capture_tree, anchor/drop_ref, diff_raw (relative, same Raw fields), names_between, blob Reader (size-capped).
- Stat-cache: (a) the user's index stat data (git racy rule: mtime < index mtime), (b) sidecar `gix-stat-cache` in the turn tmp dir (size, mtime ns, ctime ns, kind; not stored for files < 2 s old; every hit checked with has_object).
- Renames: review.rs step 3 already pairs exact-content Deleted+Added items for all backends. Similarity renames are not implemented.
- Host, 20k files, release: cold 687 ms, repeat 90 to 185 ms, git CLI 141 ms. Phone speed unmeasured.
