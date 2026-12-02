# Data-layer performance bench (host-only)

Numbers from `crates/reev-fts/tests/bench.rs` (release build, this host; phones
will be slower - treat ratios, not absolutes). Reproduce:

```
cargo test -p reev-fts --release --test bench -- --ignored --nocapture
# knobs: REEV_BENCH_ROWS (default 100000), REEV_BENCH_SNAP_ENTRIES (default 100000),
#        REEV_BENCH_DB / REEV_BENCH_SNAP_DIR split load and measure phases, REEV_BENCH_OUT=file
```

Peak RSS stayed under 14 MiB in every phase: the stores stream; nothing is held in memory.

## FTS index: 100k messages

| insert 100000 messages | 2.01 s | 49685 msg/s |
| optimize + WAL truncate | 0.13 s | |
| index file size | 54.8 MiB | 574 B/msg |

| query | p50 ms | p95 ms | hits |
|---|---|---|---|
| common Arabic word (`الاختبار`) | 53.33 | 55.35 | 20 |
| rare token (`rarex50000`) | 0.04 | 0.04 | 1 |
| multi-word (`فشل الاختبار`) | 37.00 | 40.27 | 20 |
| alef variant (`أحمد`) | 33.33 | 36.11 | 20 |
| latin (`deploy`) | 33.35 | 35.74 | 20 |
| prefix (search-as-you-type) (`الاخت`) | 53.44 | 56.25 | 20 |
| adaptive common-word | 5.03 | 5.27 | |
| recent-rank common-word | 3.44 | 3.55 | |

Peak RSS: 7.8 MiB

## FTS index: 1M messages

| insert 1000000 messages | 23.55 s | 42464 msg/s |
| optimize + WAL truncate | 1.45 s | |
| index file size | 517.1 MiB | 542 B/msg |

| query | p50 ms | p95 ms | hits |
|---|---|---|---|
| common Arabic word (`الاختبار`) | 549.03 | 562.71 | 20 |
| rare token (`rarex500000`) | 0.04 | 0.05 | 1 |
| multi-word (`فشل الاختبار`) | 374.92 | 378.54 | 20 |
| alef variant (`أحمد`) | 339.01 | 344.26 | 20 |
| latin (`deploy`) | 333.36 | 343.75 | 20 |
| prefix (search-as-you-type) (`الاخت`) | 552.85 | 559.52 | 20 |
| adaptive common-word | 42.76 | 44.78 | |
| recent-rank common-word | 33.46 | 34.62 | |

Peak RSS: 13.6 MiB

Reading: exact bm25 over a quarter million matches costs ~0.5 s at 1M rows.
That is what the hub's `search_adaptive` exists for: above the match cap it
falls back to recent-first with early stop, keeping a stopword-like query at
~43 ms p50. Rare tokens are sub-millisecond at every scale.

## Snapshot store: 100k entries (2000 turns x 50 files)

| snapshot 2000 turns (50 files each) | 4.58 s | 436.9 turns/s |
| store size | 28.9 MiB | |
| list 2000 snapshots | 0.004 s | |
| prune (retention noop) | 0.009 s | |

Peak RSS: 7.8 MiB

## Snapshot store: 1M entries (20000 turns x 50 files)

| snapshot 20000 turns (50 files each) | 79.61 s | 251.2 turns/s |
| store size | 256.5 MiB | |
| list 20000 snapshots | 0.043 s | |
| prune (retention noop) | 0.111 s | |

Peak RSS: 12.5 MiB

Store size at 1M entries: 256.5 MiB (content-addressed objects dedup repeated
content across turns). `compact` (prune + WAL checkpoint + policy VACUUM) is
covered by tests in `reev-data/tests/compact.rs`, `reev-fts/tests/compact.rs`,
`reev-snapshots/tests/compact.rs`; the policy defaults (vacuum a >=1 MiB file
when >=25% free, truncate the WAL) are proposals, not values from the TS source.
