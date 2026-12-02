# reev-data (S0)
Run: `RUSTUP_TOOLCHAIN=stable cargo test -p reev-data` (skel pins 1.90.0; built and tested here on stable 1.100.1).
- src/migrate.rs: runner.ts port (BEGIN IMMEDIATE, ledger, previousIds alias, touchedTables backup, atomic rollback, hard stop on mismatch)
- src/defs.rs + migrations/: byte-exact SQL from Node (capture.json), apply fns ported (0001 adopt, 0002 legacy decode, 0003, 0004, 0006, source-server adopt, controller-remote)
- src/backup.rs: backup.json/tables.sqlite layout, restore, retention 2
- tests/golden.rs: 37 checksums vs golden (way 1 embedded SQL, way 2 migrator ledger); tests/node_parity.rs: Node (node:sqlite) cross-checks; tests/node_fixtures.rs: real Node images; tests/behavior.rs
Known gaps: project-storage 0005 `migrateProjects` seed from legacy settings.json and 0006/0007 data corrections are not ported (guarded: 0006 refuses if projects pre-exist); backup row-hash byte parity with Node unverified; repo baseline .sql files are stale (lack 0008 columns/indexes and 2 CLI indexes), Node fixtures used as truth.
