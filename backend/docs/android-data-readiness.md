# Android data readiness (fts / recall / snapshots)

Host-run tests; nothing here has been executed on a device yet. Where the
host cannot reproduce the constraint (real flash ENOSPC, 16 KB kernels),
that is called out.

## fsync semantics on app-private storage

All three stores run SQLite in WAL mode with `synchronous=NORMAL` on
app-private storage:

- **App kill / process crash:** safe. Every commit lands in the WAL before
  the write call returns; on the next open SQLite replays the WAL. No fsync
  is needed for crash durability within the OS (the page cache survives the
  process).
- **Power loss / device reboot:** commits since the last checkpoint can be
  lost (NORMAL fsyncs only at checkpoint). Chat history accepts this window;
  checkpoint frequency bounds it: reev-data stores checkpoint every 256 WAL
  pages (`wal_autocheckpoint`), fts caps the WAL at `WAL_SIZE_LIMIT`
  (journal_size_limit), snapshots at 16 MiB.
- The stores never write outside the app's private directory, so no
  cross-app permission or scoped-storage concerns apply (file modes are
  0600/0700 since s1ad).

## 16 KB page-size alignment (Android 15+)

`.cargo/config.toml` sets, for `aarch64-linux-android`:

```
rustflags = ["-C", "link-arg=-Wl,-z,max-page-size=16384",
             "-C", "link-arg=-Wl,-z,common-page-size=16384"]
```

This covers the `reev-android` cdylib and everything statically linked into
it (including libsqlite3-sys). Host dev builds are unaffected. Not yet
verified by loading on a 16 KB-page device; check with
`readelf -lW libreev_android.so | grep LOAD` (alignments should be 0x4000)
on the next NDK build.

## Killed during WAL checkpoint

Tests: `android_readiness.rs` (reev-fts), `recall_android_readiness.rs`
(reev-data), `android_readiness.rs` (reev-snapshots). Each spawns a child
process doing heavy write traffic with explicit compactions (fts, recall)
or continuous captures (snapshots), waits for the WAL to grow past a
threshold, then sends SIGKILL at staggered phases, three rounds per store.
After every kill: reopen succeeds, integrity/quick checks pass,
`open_recovering` does not misreport the unclean close as damage, committed
rows are present, and new writes work.

## Low storage (ENOSPC)

Real flash-full conditions need a device; on host the disk-full write path
is simulated with `RLIMIT_FSIZE` (per-file size cap, `SIGXFSZ` ignored) so
SQLite's file writes fail the way a full disk makes them fail. Observed:

- The failing write returns a clean `Err` (`disk I/O error` /
  `database or disk is full` depending on which file hit the cap) — never a
  panic, never a partial commit: the failing transaction rolls back
  (entry/message counts equal the last committed state, checked exactly).
- The store stays readable on the same handle after the error.
- Once space returns (cap lifted): integrity checks pass, all committed
  data reads back intact, writes resume, and `open_recovering` reports
  `recovered=false` (ENOSPC is not misclassified as corruption).
- Snapshot store: a failed object write leaves no half object behind
  (writes go through a temp file + rename); capture and restore both work
  after space returns.

Same child-process structure as the kill tests: a fill phase under the cap,
then a verify phase without it.
