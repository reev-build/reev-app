# Token / bandwidth reduction on the data layer

Three measurements, with the worthwhile two implemented. Host-only, synthetic
corpora; see threats to validity. Reproduce:

```
cargo test -p reev-fts --release --test retrieve_bench -- --ignored --nocapture
cargo test -p reev-snapshots --release --test dedupe_bench -- --ignored --nocapture
```

## (a) FTS-backed history retrieval vs full transcript replay

Corpus: 11,100 messages (10k filler from a 200-word Arabic/Latin pool + 20
planted topics, each 5 relevant messages containing all three query terms and
50 distractors containing one). Full replay = every message + envelope =
2,012,248 bytes. Retrieval: `FtsIndex::retrieve(query, opts, max_bytes)`
(new API: search, then pack hits in rank order until the snippet bytes +
80 B/hit envelope exceed the budget).

| k (hits per query) | recall | precision | bytes over 20 queries | vs replaying per query |
| --- | --- | --- | --- | --- |
| 4 | 0.80 | 1.00 | 12,800 | ~3100x less |
| 8 | 1.00 | 1.00 | 16,009 | ~2500x less |
| 16 / 32 | 1.00 | 1.00 | 16,009 | same (only 5 messages match) |

The conjunctive multi-term query matched exactly the relevant messages, so
precision is 1.0 beyond k=5 and extra hits cost nothing. ~800 bytes answer a
query that a full transcript replay pays 2 MB for.


## (a2) vs the realistic baseline: windowed history, not full replay

The 2500x figure above compares against replaying the whole transcript per
turn, which no engine does. The realistic baseline is what engines actually
send: a sliding window of the newest messages (or a cleared history plus the
current tail), cut at a token budget. On the same labelled corpus (the
planted relevant messages are 100-11,000 messages back, outside any window
that fits a context budget), compare at equal budgets:

| budget (bytes / ~tokens) | windowed tail recall | build_history_context recall | context bytes per query |
| --- | --- | --- | --- |
| 2,048 / ~512 | 0.00 | 1.00 | 1,566 |
| 4,096 / ~1,024 | 0.05 | 1.00 | 2,589 |
| 8,192 / ~2,048 | 0.10 | 1.00 | 4,595 |

The windowed baseline only recalls a fact when it happens to be among the
newest ~50-100 messages (the 0.05/0.10 rows are the single most recently
planted topic). `build_history_context` (recency tail at <= half the budget
+ FTS retrieval over the rest, deduped by message_id) recalls every labelled
fact at every budget while using less than the budget, because only ~5
messages match each query. Against the realistic baseline the claim is no
longer a bandwidth ratio but a capability gap: facts older than the window
go from recall ~0 to recall 1.0 inside the same per-turn byte budget.

Reproduce: `cargo test -p reev-fts --release --test retrieve_bench -- --ignored --nocapture windowed`

## (b) snapshot dedupe on a realistic edit trace

Trace: 500 turns over 200 source files (~2 KiB each); each turn touches 1-5
files (append a line 90%, full rewrite 10%); every touched file is captured
pre-edit.

| measure | size |
| --- | --- |
| final workspace | 405 KiB |
| physical store (objects + index.sqlite) | 3,802 KiB (objects 3,050, index 752) |
| logical captured bytes (every pre-edit capture, no dedupe) | 3,074 KiB |
| naive baseline: full workspace copy per snapshot | 198 MiB |

Two findings: the capture-touched-files + content-addressing design is **53x**
smaller than keeping a full copy per snapshot, but per-capture efficiency is
only **~1x** (0.8x with index overhead): an appended line makes the whole file
a new blob, so file-level content addressing does no delta compression.
Chunk-level (rolling-hash) dedupe is the next lever and is NOT implemented —
it is a format change to `objects/` and not justified at these absolute sizes
(3.8 MiB for 500 turns).

## (c) compressed session export for sync

Export of 50k messages (15 words each) as JSON Lines, implemented as
`ExportOptions::compress: Option<i32>`; `import_from` sniffs the zstd magic
and decompresses transparently; the trailer SHA-256 covers the plaintext, so
verification is identical in both modes.

| format | bytes | encode time |
| --- | --- | --- |
| plain | 13,018,447 | 0.1 s |
| zstd -1 | 1,936,203 (6.7x) | 0.1 s |
| zstd -3 | 1,970,940 (6.6x) | 0.1 s |
| zstd -19 | 1,358,987 (9.6x) | 7.6 s |

Recommendation: level 3 (free at this size); level 19's extra 31% costs 76x
the time. Compression is opt-in (`None` keeps the plain format).

## Paper-ready paragraph

> We evaluated three bandwidth levers on the hub's on-device data layer.
> FTS-backed retrieval replaces both transcript replay and the windowed
> history engines actually send: over a labelled 11,100-message corpus, a
> byte-budgeted window of the newest messages recalled 0-10% of the facts
> later turns need (only what happened to be recent), while a recency tail
> plus FTS retrieval under the same per-turn budget recalled 100% at every
> budget tested (2-8 KiB, i.e. ~500-2,000 tokens). The rewind store's
> capture-only-touched-files design with content-addressed objects is 53x
> smaller than full-copy snapshots on a 500-turn edit trace, but file-level
> dedupe gains nothing over the logical capture bytes (0.8x), showing the
> absence of delta compression as the remaining lever. Session export for
> sync shrinks 6.6x with zstd at level 3 at negligible encode cost (0.1 s for
> 13 MB), with plaintext-equivalent integrity via a plaintext SHA-256
> trailer.

## Threats to validity

- **Synthetic, author-labelled corpora.** The retrieval corpus is small,
  single-session, and planted so relevant messages contain the exact query
  terms; real queries over real chats are noisier, so treat recall/precision
  as upper bounds. The byte-reduction ratio scales with transcript length and
  is less corpus-sensitive than the quality numbers. The (a2) windowed
  baseline numbers share this caveat: real windows sometimes do contain the
  needed fact, so the recall gap narrows on real chats; the structural point
  (a window cannot recall what aged out of it) stands.
- **Short messages.** The filler averages ~15 words; longer real messages
  shrink the retrieval ratio (snippets grow) and inflate the zstd ratio
  (natural text compresses better than random word soup, then again the
  Arabic-heavy real corpus differs).
- **The edit trace is append-heavy.** Traces dominated by whole-file rewrites
  or by re-capturing unchanged files shift the dedupe ratio in either
  direction; 53x vs full-copy is specific to this trace shape.
- **Host-only timing.** Encode times are one x86-64 workstation, release
  build; phones are slower but the size ratios are device-independent.
- **Retrieval precision assumes conjunctive matching.** Single-term or
  stopword-like queries return distractors; the `scan_cap` bound (2000 here)
  also caps recall for very common terms by design.
