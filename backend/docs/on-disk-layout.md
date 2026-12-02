# On-disk layout (reproducibility reference)

Every byte the hub persists, per store: file names, journal/ledger formats,
version markers, and the artifacts migrations and recovery leave behind. This
is the layout a fresh checkout must reproduce to replay the migration matrix
(`docs/migration-matrix.md`) and the fault-injection suite.

Owned-by column: **CLI** files are created and migrated by the TypeScript CLI;
the Rust crates only ever read them. **Rust** files are created, migrated and
written by the Rust crates only. Rust code never writes a CLI-owned file.

## CLI db.sqlite (CLI-owned, Rust read-only)

- `db.sqlite` plus `-wal`/`-shm` side files (WAL mode).
- Journal table `schema_migration(id TEXT PRIMARY KEY, checksum TEXT NOT NULL,
  app_version TEXT, applied_at INTEGER NOT NULL)`.
- Migrations are content-addressed: `checksum` is the SHA-256 of the step's
  SQL after JS-style trimming. A journal entry whose checksum no longer
  matches the step this build ships is a hard stop (`ChecksumMismatch`) — that
  is corruption or a conflicting build, never a normal upgrade.
- **Downgrade policy: tolerant.** Journal ids this build does not know are
  kept untouched, so an older build opens a newer file and ignores the extra
  rows. (Ported TS behavior; covered by
  `reev-data/tests/downgrade.rs`.)

## Tasks db.sqlite (CLI-owned, Rust read-only)

- Same WAL setup. Two journals: `tasks_schema_migration(id TEXT PRIMARY KEY,
  checksum TEXT NOT NULL, time_applied INTEGER NOT NULL)` for the tasks base
  scope, and `schema_migration(...)` for the project-storage scope.
- Same checksum hard-stop and same downgrade tolerance as the CLI store.

## fts.sqlite (Rust-owned)

- `fts.sqlite` plus `-wal`/`-shm` (WAL, foreign keys on).
- Ledger `_reev_migrations(version INTEGER PRIMARY KEY, name TEXT NOT NULL,
  checksum TEXT NOT NULL, applied_at INTEGER NOT NULL)` — append-only; a
  shipped entry is never edited, a new version is appended.
- Tables: `sessions`, `messages`, `meta(key,value)`, `sync_state`, plus FTS5
  virtual tables `msg_fts(body)` and `session_fts(title)` with
  `tokenize='unicode61 remove_diacritics 2', prefix='2 3'`.
- Current schema version **3** (`reev_fts::SCHEMA_VERSION`). v3 adds
  `messages.sum`, a per-row SHA-256 content checksum used by `deep_check` to
  detect row tampering that `PRAGMA integrity_check` cannot see.
- `meta.norm_version` records the text-normalizer version (with option
  suffixes, e.g. clitic stripping enabled). A normalizer change rebuilds the
  index on open.
- **Downgrade policy: refuse.** A ledger entry newer than this build is
  rejected with a "refusing to downgrade" error and nothing is written
  (`reev-fts/tests/migration_matrix.rs`).
- Artifacts next to the file:
  - `fts-backups/pre-v<X>-to-v<Y>.sqlite` — byte copy taken before a
    multi-version migration.
  - `fts.sqlite.corrupt-<unix-ts>` — a file that failed the integrity check,
    moved aside by `open_recovering` before restoring from the newest good
    backup.

## recall.sqlite (Rust-owned)

- `state/recall.sqlite` plus WAL side files.
- Same `_reev_migrations` ledger format as fts; current version **2** (v2 adds
  the `sum` column to `recall_entry` for content checksums).
- **Downgrade policy: refuse**, same error shape as fts
  (`reev-data/tests/downgrade.rs`); the stored entries and unknown tables are
  left intact so a newer build can still open the file later.
- Retention limits (proposal, not from the TS source): at most 2000 entries
  and 64 MiB of proposal bodies per store.

## snapshots/ (Rust-owned)

Directory, not a single file:

- `objects/<2 hex>/<62 hex>` — content-addressed file bytes named by SHA-256
  (dedup across snapshots; written via `tmp/` + atomic rename; verified on
  restore).
- `tmp/` — in-flight writes, swept by prune.
- `index.sqlite` plus WAL side files — snapshot, entry and object metadata.
  Its schema version is stamped in `PRAGMA user_version`; current **1**, and 0
  means a store written before stamping existed (treated as upgradable).
- **Downgrade policy: refuse.** `user_version` greater than this build's
  version fails open with "snapshot store schema N is newer than this build
  supports" (`reev-snapshots/tests/schema_matrix.rs`).

## Compaction behavior (all SQLite stores)

- `reev_data::compact::CompactPolicy` drives VACUUM + WAL checkpointing for
  all four SQLite stores via each store's `compact()` (defaults are a
  proposal). Snapshot GC additionally prunes unreachable `objects/` files.
- Two WAL-specific findings the implementation relies on
  (`reev-data/tests/compact.rs`):
  - In WAL mode, VACUUM rewrites the main file but the space is not released
    until a **second** checkpoint runs after it.
  - A TRUNCATE checkpoint reports `(0,0,0)` frames, so frame counts come from
    a PASSIVE pass run before the truncate.

## Summary of downgrade behavior

| Store | Newer file opened by older build |
| --- | --- |
| CLI db.sqlite | tolerated: unknown journal ids kept, nothing refused |
| tasks db.sqlite | tolerated: same |
| fts.sqlite | refused, "refusing to downgrade", nothing written |
| recall.sqlite | refused, nothing written |
| snapshots/index.sqlite | refused at open |

All stores: a known journal entry with a mismatched checksum is a hard stop,
regardless of direction.
