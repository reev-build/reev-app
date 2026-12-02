# Host integration checklist: data layer

How the host app (Android APK / desktop hub) wires the four data stores at
process start and in background jobs. The sequence below is executable: it is
exactly what `reev-snapshots/tests/app_start.rs` simulates, including recovery
from a damaged main file in every Rust-owned store.

Ownership rule: **Rust never writes the CLI db.sqlite.** The tasks db is
migrated by the Rust port of the CLI migrator (`db::migrate_tasks_index`) but
never gains new migration steps. Both are CLI-owned data.

## Paths (app files dir root = `<files>`)

| Store | Path | Owner |
| --- | --- | --- |
| FTS index | `<files>/fts/fts.sqlite` (+ `-wal`/`-shm`) | Rust (reev-fts) |
| FTS backups | `<files>/fts/fts-backups/*.sqlite` | Rust |
| Recall | `<files>/state/recall.sqlite` (+ WAL) | Rust (reev-data) |
| Snapshots | `<files>/snapshots/{objects,tmp,index.sqlite,index-backups}` | Rust (reev-snapshots) |
| CLI store | `<files>/cli/db.sqlite` (+ WAL) | CLI, Rust reads only |
| Tasks store | `<files>/tasks/db.sqlite` (+ WAL) | CLI schema, Rust migrator port |

## App start (in this order)

1. **Snapshots first**: `SnapshotStore::open_recovering(<files>/snapshots,
   Config::default())`. Workspace safety comes first so a restore can be
   offered before any new edits land. On `RestoredBackup` / `Recreated`, keep
   `entries_marked_lost` for the UI banner.
2. **FTS**: `FtsIndex::open_recovering(<files>/fts/fts.sqlite)`. If
   `recovery.needs_resync()` (anything but a healthy open), queue
   `sync_from_cli` — the index is derived data and is rebuilt from the CLI
   store; never block start on the resync. The full integrity check is
   policy-gated inside `open_recovering`: it runs after an unclean shutdown
   (`fts.sqlite.open` marker present), when the `last_full_check` stamp is
   older than a week, or when the stamp is missing; a clean recent restart
   skips it (measured: 16.6 s -> 0 ms at 1M messages). The host does not need
   to manage the marker; clean drops remove it.
3. **Recall**: `RecallStore::open_recovering(<files>/state/recall.sqlite,
   RecallLimits::default())`. A `true` flag means the store was recreated
   empty; that is acceptable (entries are regenerable) and needs no UI.
4. **CLI / tasks**: open read paths only after the three Rust stores are up.
   Apply `db::migrate_tasks_index` (idempotent; zero new steps). Both stores
   are downgrade-tolerant: unknown journal ids are kept, never refused.

Every `open_recovering` keeps the damaged file as `<name>.corrupt-<ts>` next
to the original. Surface the path in diagnostics; sweep after a few days.

Non-damage errors (newer schema, checksum mismatch, permissions, disk full)
are returned, never recovered past. A newer schema means the app was
downgraded: show the "update the app" error and stop; do not delete anything.

## Background / idle jobs

| Job | Call | Cadence (proposal) |
| --- | --- | --- |
| FTS backup | `FtsIndex::backup_database(<files>/fts/fts-backups/auto-<ts>.sqlite)` | daily, and automatic before every migration |
| FTS compaction | `FtsIndex::compact(None, &CompactPolicy::default())` | weekly, idle only |
| Recall compaction | `RecallStore::compact(None, &CompactPolicy::default())` | weekly, idle only |
| Snapshot maintenance | `SnapshotStore::maintenance(true)` (prune + reconcile + WAL truncate + index backup) | at most daily, and on app-background |
| Snapshot index compaction | `SnapshotStore::compact(None, &CompactPolicy::default())` | weekly, idle only |
| `.corrupt-*` sweep | delete artifacts older than 3 days | with daily maintenance |

All cadences and `CompactPolicy` defaults are proposals, not TS-source
behavior.

## Low battery

When the OS reports low battery / battery-saver:

- Skip all compaction and backup jobs above; they are deferrable by design.
- Keep normal writes. They are single WAL transactions with autocheckpoint;
  correctness does not depend on the background jobs.
- Snapshot `maintenance` still runs on app-background only if the device is
  charging; otherwise defer to the next idle window.
- Never skip `open_recovering` at start: recovery is not optional work.

## CI

`cargo test -p reev-fts --test latency_gate` is the query-latency regression
gate: p95 budgets relative to a same-process full-scan calibration (rare-term
1.0x, common/prefix 2.0x, 750 ms absolute backstop) over a deterministic 30k
row corpus. Run it in the normal suite; it takes ~2 s.
