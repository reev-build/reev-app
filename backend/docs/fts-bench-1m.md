# FTS search at 1M rows, synthetic Arabic text
Tool: `cargo run --release -p reev-fts --example bench_1m -- load|query <db> [rows]`. Host (x86_64 Linux sandbox), release build, NOT a phone: expect several times slower on mobile cores and flash. Text: 20k-word vocabulary, Zipf-like frequencies, a third of the words carry tashkeel, 6 to 15 words per message, 40 messages per session. Real chat text has a different frequency curve; the head words here match about a fifth of all rows, which is the worst case for ranked search.

| Measure | Result |
|---|---|
| Load 1M rows (5000-row batches, one transaction each) | 16.3 s (61k rows/s) |
| optimize | 1.0 s |
| DB size | 438 MB (about 438 bytes per message incl. index) |
| Open of existing DB | 0.5 ms |
| deep_check (quick_check + FTS integrity + counts) | 6.4 s |

Search (limit 20, 20 runs each, ms):
| Case | p50 | p95 |
|---|---|---|
| most common word (matches ~20% of rows) | 363 | 371 |
| word rank 50 | 29.7 | 30.4 |
| word rank 2000 | 10.2 | 11.0 |
| rare word | 0.1 | 0.2 |
| two common words (AND) | 116 | 117 |
| three words | 5.6 | 6.0 |
| 2-letter / 3-letter prefix | 128 / 126 | 134 / 131 |
| tashkeel in query / stripped query (same hits) | 365 / 362 | 374 / 372 |
| common word + one session | 108 | 114 |
| common word + role filter | 243 | 250 |
| common word + ts range | 122 | 125 |
| common word, best per session | 387 | 397 |
| common word, page 50 | 373 | 381 |
| search_sessions (titles) | 0.0 | 0.0 |
| find_in_session (40 msgs) | 0.1 | 0.1 |

Reading: queries that include at least one selective word are fast (under 30 ms). Queries made only of stopword-like terms rank hundreds of thousands of rows (bm25 needs all of them): 120 to 390 ms here. Tashkeel does not cost anything (normalization is applied at index and query time).
Tried and rejected: for a session filter, driving the query from `messages` (CROSS JOIN) was slower (714 ms) because FTS5 still evaluates the whole MATCH. Not applied.
## Stopword fix (implemented in s1o)
`SearchOptions.rank: Rank::Relevance` (default, unchanged) or `Rank::Recent` (newest first, stops after `limit`); `SearchOptions.scan_cap: Option<usize>` ranks only the newest N matches; `FtsIndex::search_adaptive(query, opts, cap)` counts matches up to `cap + 1` and returns `(hits, degraded)`: exact relevance when the query matches at most `cap` messages, else Recent. Hub params: `rank` ("relevance" | "recent"), `scanCap`.
Same 1M-row DB, ms (p50):
| Case | Relevance | Recent | scan_cap 20000 |
|---|---|---|---|
| most common word | 361 | 29 | 45 (cap 5000: 33) |
| two common words | 117 | 19 | 42 |
| 2-letter prefix | 133 | 2.7 | 21 |
| common word + role filter | 247 | 29 | n/a (filters apply after the cap) |
| common word, best per session | 382 | 30 | n/a |
| adaptive, cap 20000, most common word | | 38 (degraded=true) | |
| adaptive, cap 20000, selective word | 11 (degraded=false) | | |
Caveats: Recent order is index insertion order (follows message arrival, not `ts`). With a scan_cap, filters run after the cap, so a filtered query can return fewer than `limit` hits. A cap of 20000 is a proposal; the UI should show "showing recent matches" when `degraded` is true.
