# SQLite build-flag audit (size)

## Current state
`reev-data` (bundled + backup) and `reev-services` (bundled) both pull `rusqlite 0.32` with
`bundled`, which compiles SQLite from the vendored C source via `libsqlite3-sys 0.30.1`.
The bundled build enables by default: FTS3 + FTS3_PARENTHESIS, FTS5, JSON1, RTREE, SOUNDEX,
STAT4, COLUMN_METADATA, DBSTAT_VTAB, LOAD_EXTENSION, API_ARMOR.

## Usage audit
Grep over all SQL in reev-data/src and reev-services/src: plain `CREATE TABLE` / `CREATE
INDEX` / CRUD only. No `USING fts5`, no FTS3/4, no `MATCH`, no RTREE, no SQL JSON functions
(`json_extract`, `->>`, ...), no `soundex`, no `load_extension`. The `json_if*` grep hits are
a Rust helper (`read_json_if_exists`) on files, not SQL. The two crates also enable no
rusqlite Rust-side features that need those modules (`backup` only).

## Measured saving (x86_64 proxy .so, tuned release profile from PERF_BUDGET)
Setting `LIBSQLITE3_FLAGS` (applied by libsqlite3-sys build.rs after its defaults, so `-U`
undefines them):

```
LIBSQLITE3_FLAGS="-USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS \
  -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -USQLITE_ENABLE_JSON1 \
  -USQLITE_SOUNDEX -USQLITE_ENABLE_LOAD_EXTENSION"
```

- same code, default flags: libreev_android.so = 10,985,448 B
- same code, flags above:  10,716,232 B
- saving: 269,216 B (-2.45% of the whole .so; ~1/3 of SQLite's own text)

Verification: `cargo test -p reev-data -p reev-services` all green with the flags applied
(14+10+5+10+3+9+13 tests). FTS5 future use (e.g. message full-text search) would need the
flags revisited — the mechanism is one env var, no patching.

Side benefit: dropping `ENABLE_LOAD_EXTENSION` removes SQLite's dlopen surface on-device.

## Application options (pick one; none applied to the tree)
1. `.cargo/config.toml` `[env] LIBSQLITE3_FLAGS = "..."` — repo-local, applies to all builds.
2. CI/build-script env — keeps dev machines free to use full SQLite.
Not applied because the choice affects every consumer of the workspace; the transport/build
owner should pick the placement. The measurement above is reproducible with option 2.
