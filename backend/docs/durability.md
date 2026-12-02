# Data durability policy

## What is tested (host, SIGKILL of a child process at 8 different moments)
| Operation | Test | Guarantee |
|---|---|---|
| FTS bulk writes | reev-fts/tests/crash.rs `kill_during_bulk_writes_never_corrupts` | opens, deep check ok, committed rows never vanish, each 200-row batch all or nothing |
| FTS export | `kill_during_export_keeps_previous_file_valid` | published file is always complete (tmp `.part` + fsync + rename); the old file survives a killed overwrite |
| FTS import | `kill_during_import_is_all_or_nothing` | one transaction: 0 or all rows |
| FTS open + migration | `kill_during_migration_leaves_old_or_new_schema` | v1 file with data, killed while upgrading: next open ok, no recovery needed |
| Generic migration tx (300k rows) | reev-data/tests/crash_migrate.rs | file is fully old or fully new, integrity ok, next start finishes it |
| Snapshot writes | reev-snapshots/tests/crash.rs | every File entry has an object whose bytes hash to its name; orphans/tmp swept by prune |
Not covered: power loss (needs a device or VM block-layer fault injection). With WAL + synchronous=NORMAL a power loss can drop the last transactions but cannot corrupt the file.

## WAL checkpoint policy
- FTS and snapshot DBs: WAL, synchronous=NORMAL, busy_timeout 5 s, `journal_size_limit` 16 MB. reev-data DBs use `db::apply_pragmas` (WAL, NORMAL, wal_autocheckpoint 256 pages, no mmap).
- FTS and snapshot DBs keep SQLite's default auto-checkpoint (1000 pages, about 4 MB with 4 KB pages).
- `maintenance()` (FTS: optimize + `wal_checkpoint(TRUNCATE)`; snapshots: prune + reconcile + TRUNCATE + optional index backup) runs when the app goes to background and on a daily idle job, and after a bulk import. Never on the UI thread (use SharedHub::call_async).
- The CLI db.sqlite is never written or checkpointed by Rust.

## Corruption recovery
- `FtsIndex::open_recovering(path)`: `quick_check` on the file, then open, then FTS5 integrity check + row-count cross-check. Damage means: move the file (and -wal/-shm) to `<name>.corrupt-<unix ts>`, restore the newest backup in `fts-backups/` that passes `quick_check` and the deep check, else create an empty index. Returns `Recovery{action, damaged_moved_to, reason}`; when `needs_resync()` the caller runs `sync_from_cli` (the index is derived from the CLI store, so nothing is lost for good).
- Errors that are not damage (newer schema, tampered migration ledger, permission, disk full) are returned and the file is not touched.
- `SnapshotStore::open_recovering(dir, cfg)`: same flow on `index.sqlite` with `index-backups/`. When no backup exists the snapshot history is lost (`Recreated`); object files stay until `prune` sweeps them. After a restore, `reconcile()` marks entries whose object file is missing or short as Skipped("object lost"), so a rewind reports incomplete instead of silently wrong.
- Backups: `FtsIndex::backup_rotating(dir)` and `SnapshotStore::backup_index()` write `auto-<ts>.sqlite` through VACUUM INTO, verify it, then keep the newest 3. Take one daily and before a risky upgrade (the migrator already writes `pre-vN-to-vM.sqlite`).
- Keep `.corrupt-*` files 7 days for diagnostics, then delete (`reev_data::retention`).

## Retention and size caps (defaults are proposals, change in one place)
| Data | Rule | Where |
|---|---|---|
| Snapshot objects | 30 days, then total object bytes <= 512 MB, oldest snapshot first, then object GC | `Config{retention_days, max_bytes}` |
| Turn recorder rows (tree ids, manifests) | 30 days and at most 5000 turns, oldest first, git anchor refs dropped | `Config{max_turns}` (new) |
| Snapshot tmp files | older than 1 h swept | prune |
| FTS backups, snapshot index backups | newest 3 | `KEEP_BACKUPS`, `KEEP_INDEX_BACKUPS` |
| Migration backups `pre-v*.sqlite` | newest 2 always, 60 days, 256 MB | `retention::Policy::MIGRATION_BACKUPS` |
| User exports | newest 5 always, 90 days, 1 GB | `Policy::EXPORTS` |
| Log files `*.log` | 14 days, 50 MB, newest 2 kept | `Policy::LOGS` |
`reev_data::retention::prune_dir(dir, &policy, now)` applies age first, then the size cap oldest-first, never touching the newest `keep_min` files.
"Recorder logs" were read as the turn recorder table plus any rolling log files; no other recorder store exists in the Rust crates.
