# Data cost at scale (host measurements, for the paper)

Cold-start time to first query per store, snapshot restore time, and memory
high-water during compaction. Source: `reev-fts/tests/cold_start.rs` and
`reev-snapshots/tests/restore_bench.rs` (both `#[ignore]d`, release build):

```
cargo test -p reev-fts --release --test cold_start -- --ignored --nocapture
cargo test -p reev-snapshots --release --test restore_bench -- --ignored --nocapture
```

Corpus: the Arabic/Latin mix from `bench.rs` (`text(i)`), one session, 30%
common-term overlap; snapshot workspace: 2000 small source files (~0.5 MiB
payload) with 300 turn snapshots plus one full-workspace snapshot.

## Results (this host, release, warm page cache)

| Store / operation | 100k messages | 1M messages |
| --- | --- | --- |
| fts file size | 51 MiB | 509 MiB |
| fts `open` (migration check) | <1 ms | <1 ms |
| fts `open_recovering` (adds `quick_check`) | 1570 ms | 16578 ms |
| fts first query, rare term | 0.2 ms | 0.2 ms |
| fts first query, common term (relevance, scan_cap 2000) | 2.7 ms | 12.9 ms |
| fts compact, no vacuum needed | 127 ms | 1246 ms |
| fts compact, real VACUUM (30% of rows deleted) | — | 2446 ms |
| fts peak RSS during that VACUUM | — | 15.8 MiB |

| Other stores | value |
| --- | --- |
| recall `open_recovering` at cap (2000 entries x 400 B) | 0.6 ms |
| recall first `get` | 0.13 ms |
| snapshots `open` (301 snapshots) | <1 ms |
| snapshots `open_recovering` | 6 ms |
| snapshots `list` (301 snapshots) | 0.3 ms |
| snapshots restore, full 2000-file snapshot | 164 ms |
| snapshots `maintenance(backup=true)` | 10 ms |
| snapshots peak RSS during maintenance | 6.4 MiB |

## Findings

1. **The integrity check dominates cold start.** `quick_check` inside
   `open_recovering` is linear in file size, while the plain migration-check
   `open` is under 1 ms at both scales and first queries are single-digit ms.
   IMPLEMENTED (s1z): the full check now runs only after an unclean shutdown
   (marker file) or weekly (`last_full_check` meta stamp); a clean recent
   restart skips it (`open_recovering_skip` = 0 ms at 1M).
   Timing breakdown on the same 1M / 509 MiB corpus (`timing_breakdown_1m`),
   which reconciles the two per-MiB figures an earlier draft cited (30 vs
   15 ms/MiB): `quick_check` alone is **10 ms/MiB** (5.1 s); `deep_check`
   (quick_check + FTS integrity + per-row checksums) is **23 ms/MiB** (11.7 s);
   `open_recovering` before this change ran `quick_check` twice (once as
   `file_check`, once inside `deep_check`), so its ~30 ms/MiB was the sum of
   both, while 15 ms/MiB approximated a single pass plus checksums. With the
   new policy the full path costs ~20 ms/MiB warm (10.1 s) and the clean
   restart path is free.
2. **Query latency is flat in rows.** Rare-term p95 is 0.2 ms at both scales;
   the common-term query grows slowly (2.7 -> 12.9 ms) and stays bounded by
   `scan_cap`, consistent with the CI gate budgets in
   `reev-fts/tests/latency_gate.rs`.
3. **Compaction memory is a non-issue on host**: peak RSS during a real
   540 MiB VACUUM + double checkpoint was 15.8 MiB total process high-water,
   i.e. single-digit MiB attributable to compaction itself.
4. **Snapshot restore is file-count bound**: 164 ms for 2000 files
   (~80 µs/file), maintenance is 10 ms at 301 snapshots.

## Threats to validity

- **Host, not phone.** Numbers are from one Linux x86-64 workstation, release
  build, warm page cache. Phone storage (eMMC/UFS), slower cores, and cold
  caches will inflate every absolute number, plausibly several-fold; only the
  scaling relationships (quick_check linear in file size, query latency flat
  in rows, restore linear in file count) should be cited as device-relevant.
- **Synthetic corpus.** The message mix is author-labelled synthetic
  Arabic/Latin text; real corpora change term distributions, FTS segment
  shapes and therefore both index size and query cost.
- **Single process, sequential runs.** Cold-start measurements share a
  process with the build that just wrote the data; allocator state and cache
  warmth differ from a real app start.
- **RSS attribution.** VmHWM is a process-wide high-water mark; the
  compaction peak includes whatever the process had already touched, so it is
  an upper bound, not a precise attribution.
- **The VACUUM case was forced.** 30% of rows were deleted in one contiguous
  block to cross the policy's 25% free threshold; organic churn frees pages
  more slowly (an interleaved 30% delete freed only 1.5% of pages).
- **Snapshot payload is small files.** Restore cost per file is dominated by
  metadata and writes; large-file restores have a different profile (hash
  verification dominates).
