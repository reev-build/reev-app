# Schema migration matrix
| Store | Versions | Upgrade tested | Downgrade / tamper refusal | Tests |
|---|---|---|---|---|
| reev-data Migrator (generic) | list of 4 incl. a data step | every start v0..v4 reaches v4 with the same data; second apply is a no-op; failed step rolls back only itself | newer DB (v5 vs list of 4, and v4 vs a build with 2) refused unchanged; edited SQL, renamed, gap in list refused | reev-data/tests/migration_matrix.rs (4) |
| FTS index (`fts.sqlite`) | v1, v2 | empty file, v1 with 500 rows (normalizer also older -> rebuild), reopen of latest is a no-op; the `pre-vN-to-vM.sqlite` backup is a healthy old-schema copy that the new build can open | ledger version 3: `Migration(Newer)` from both `open` and `open_recovering`, file bytes unchanged, no backup, no `.corrupt` file; edited checksum: `Tampered` | reev-fts/tests/migration_matrix.rs (5) |
| Snapshot index (`index.sqlite`) | PRAGMA user_version 0 (unstamped, before and after the turns table) and 1 | layout A (no turns table) upgrades in place with data kept; fresh store stamped; reopen is a no-op | user_version 2: `Error::Unavailable("... newer ...")` from `open` and `open_recovering`, file unchanged, not treated as damage | reev-snapshots/tests/schema_matrix.rs (3) |
| CLI db.sqlite, tasks-index | frozen journals | out of scope here (golden fixtures in earlier packages) | no new migrations allowed | existing |
When a new migration is added: add its start version to `build_at` in the FTS matrix, bump `LATEST`, and for snapshots bump `SCHEMA_VERSION` and add the old layout to `schema_matrix.rs`.
