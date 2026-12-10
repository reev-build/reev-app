# Disk growth: measured, not estimated

Tree: `reev-build/reev-app@62253d9` (`sha256 cd84d21a565e6ba7b7f98f2f040a9dbb6bc02bdfba200a2d505c13b2a8eec4c9`).
Run: 2026-12-06, Linux x86_64, `cargo test -p reev-agent-core --test disk_growth_probe`.

## 1. Method, and what this measurement cannot tell you

Read this before the numbers.

**What actually ran.** The real engine (`reev-agent-core`) and the real on-disk store (`FileStore`,
`crates/reev-agent-core/src/store.rs`) from the tree above. A scripted model stood in for the provider,
and a tool runtime returned output at the exact per-result caps read out of this tree:

| bound | value | where |
| --- | --- | --- |
| one Bash result | 10,000,000 bytes | `crates/reev-agent-tools/src/bash.rs:15` (`MAX_CAPTURE_BYTES`) |
| untrusted/page text | 60,000 chars | `crates/reev-agent-core/src/engine.rs:144` (`untrusted_output_cap_chars`) |

**What that means.** Every byte count below is what the writers really wrote, measured with
`std::fs::metadata` before and after each turn. The *input sizes* are chosen at the caps, not observed
on Ahmed's phone. This measures amplification and layout, not his usage.

**What I did not run.** No Android device, no emulator, no model API. So: nothing here covers
`cacheDir` (screenshots, share staging), the `rows-spill` publisher path, the `exec` job-log path,
the snapshot store, or the FTS maintenance schedule. Those are covered in section 4 by reading code,
and are labelled as such.

**Two harness choices that change the shape of the result.**

1. In the main run auto-compaction is switched off (`context_window` raised) so the writers are seen
   in isolation. Section 3 is the same probe with the default window, where compaction fires.
2. The probe was OOM-killed on this box at turn 5 and 6 (the engine holds every 10 MB tool result in
   the message list, and the scripted model keeps a copy of every request). The run below is 4 turns,
   which is the largest that completes here. That memory behaviour is real and is why compaction exists;
   it is not a disk finding.

The probe is a local file (`crates/reev-agent-core/tests/disk_growth_probe.rs`) plus one added
`[dev-dependencies]` line (`reev-fts`) for the search measurement. Nothing in the tree's own code was
changed. Re-running needs the same two edits.

## 2. The numbers

One turn = the scripted shape asked for: three Bash calls, each returning exactly the 10 MB cap, plus
one browser page read at 60 KB. 30,060,000 chars delivered per turn.

| turn | `messages.jsonl` grew | `events.jsonl` grew | turn total |
| --- | --- | --- | --- |
| 1 | 32,184,390 | 32,185,841 | 64,370,256 |
| 2 | 32,184,379 | 32,185,838 | 64,370,218 |
| 3 | 32,184,381 | 32,185,840 | 64,370,221 |
| 4 | 32,184,384 | 32,185,843 | 64,370,227 |

After 4 turns, in `filesDir/agent/sessions/<session>/`:

```
events.jsonl     128,743,362   76 lines
messages.jsonl   128,737,534   32 lines
meta.json                949
TOTAL            257,481,845   (245.5 MiB)
```

Delivered to the session: 120,240,000 chars over 16 tool calls. **Stored / delivered = 2.14x.**
`wire-spill.jsonl` stayed at 0 bytes (no client was attached, so the publisher never spilled).

Where 2.14x comes from, exactly: each tool result is written once into `messages.jsonl` and once into
`events.jsonl`, and JSON escaping costs 7.1% on top of the raw content (32,184,390 / 30,060,000 =
1.0707 per copy). Two copies at 1.07 is 2.14.

**What 6 GB would take at this rate.** 6 GB / 64.37 MB per turn ≈ **96 turns** of shell-heavy work,
with no leak, no bug and nothing unusual. Half that if the user's turns average one or two capped
results instead of three.

## 3. With the default window (compaction on)

Same probe, `context_window` left at its default. Auto-compaction fires after the first turn:

```
turn 1  64,370,659 bytes
turn 2     123,027
turn 3  64,249,274
turn 4     123,027
turn 5  64,249,278
turn 6     123,030
after 6 turns: events.jsonl 96,623,070   messages.jsonl 96,615,198   (193,239,218 total)
```

`compact.started reason=auto estimatedTokens=10,000,048`, then `compact.completed
summarizedMessages=8`, then `summarizedMessages=11`. Each compaction consumed a real model call, and
each one **rewrote `messages.jsonl` and left `events.jsonl` untouched** — `store.rs:216` says it
plainly: *"Rewrites only the message log: the event log and the wire spill stay."*

So the transcript has two files: one that compaction can shrink, and one that only ever grows.
The second one is the one that ends up at 96.6 MB after six turns.

## 4. Where the bytes land, by path template

The app's own storage screen (`app/lib/shell/storage_usage.dart:140-149`) names these. What each one
did in this run:

| template | measured | status |
| --- | --- | --- |
| `$filesDir/agent/sessions` | 245.5 MiB for 4 turns | **measured**, unbounded (section 2) |
| `$filesDir/rows-spill` | — | code only: append-only, no size cap (`reev-protocol/src/publisher.rs:217-250`); pruned only for sessions that no longer exist (`reev-android/src/lib.rs:299-320`) |
| `$filesDir/exec` | — | code only: bounded, 10 MB per job, logs pruned after 24 h (`bash.rs:30,78,247`) |
| `$filesDir/search` | 90,112 bytes | **measured**, but see below: it indexed 1 message out of 32 |
| `cacheDir` | 0 bytes | **measured**; this probe writes nothing there |

**The search index stopped covering the session.** Feeding the real store above through the real
`reev-fts` feeder with default options:

```
FeedReport { sessions_seen: 1, sessions_indexed: 1, sessions_truncated: 1, messages_indexed: 1 }
```

One session, 32 messages, and exactly **one** message indexed, because `FeedOptions::default()`
(`reev-fts/src/feed.rs:41-44`) caps a session at `max_session_bytes = 8 MB` and a single capped Bash
result is already 10 MB. Past that size the session contributes "its newest messages only", so search
in that conversation returns nothing but the last message. One turn crosses the threshold.

## 5. What this says about the 6 GB

- **It does not need a leak.** ~96 shell-heavy turns at the cap reach 6 GB in `agent/sessions` alone,
  and the store lives in `filesDir`, not `cacheDir` (`reev-android/src/lib.rs:509`, `storage_usage.dart:140`).
  If Ahmed used Clear storage, that history is gone and every fix aimed at `cacheDir` aims at the
  wrong directory.
- **The screenshot path is the faster explanation.** Uncapped screenshots at 0.5-6 MB/s exceed this
  rate several times over, and that path is already capped on this tree.
- **The growth is 2.14x the tool output the user actually saw**, split evenly between a file that can
  be compacted and one that cannot.

## 6. Not covered here

- Real device write amplification (fsync, SQLite WAL, filesystem block size).
- `rows-spill` and `exec` measured live: both need the hub and the real Bash tool running.
- Snapshot store growth (`reev-snapshots`): the 512 MB cap is inert because `maintenance`/`prune` is
  called only from `reev-android-smoke` (separate finding).
- Anything about `cacheDir` beyond "this probe wrote 0 bytes there".

## 7. The instrument: what the next build reports on its own

Sections 1-6 measured the writers off the device. None of them could say which path grew on the phone, and
the answer needed someone to watch Android settings and clear storage by hand. That is not a measurement,
so the app now takes it.

`crates/reev-hub/src/growth.rs` runs one thread. Every 20 s it sizes each writer root with `stat` only,
takes the delta against the previous sample, and rewrites `<files>/disk-growth.json`. Every window that
moved leaves one logcat line:

    REEV_DISK_GROWTH samples=41 window_ms=20003 sample_ms=17 top=sessions peak_bps=1048584 sessions:delta=20971686 rate_bps=1048584 peak_bps=1048584 added=20971686 reclaimed=0

The document carries, per writer (`sessions`, `rows-spill`, `exec`, `search`, `snapshots`, `attachments`,
`cache`) and for the `files` and `cache` roots: `bytes`, `files`, `delta_bytes`, `rate_bps`,
`peak_rate_bps`, `added_bytes`, `reclaimed_bytes`, `partial`. `top`/`top_rate_bps` name the fastest grower
since the loop started; `burst`/`burst_rate_bps` name the fastest one in the last window. A burst that
lasted a single window is still in the document after it stops, which is the point: a burst that fills a
phone is over before anyone looks at it.

### What it costs, measured

| what | measured | where |
| --- | --- | --- |
| one sample, 1000 files | 4 ms | `the_sample_cost_is_published_rather_than_claimed` |
| one sample, 5000 files | 17 ms | `a_heavy_users_store_fits_one_row_budget_and_still_costs_milliseconds` |
| the document | 1288 bytes, fixed shape | `the_document_is_a_fixed_shape_rewritten_in_place` |
| a 10 MB Bash result through the real store | 20,971,686 bytes attributed to `sessions`, exact to the byte (2.00x the payload) | `tests/disk_growth_attribution.rs` |

At a 20 s interval a 17 ms sample is under 0.1% of one core. The document is rewritten only when a window
moved, plus a five-minute heartbeat, and its size does not depend on how long the app has run: it carries
no history.

### What it cannot say, and what to read instead

- It measures the size of a path, not the bytes written to it. A writer that rewrites a file in place shows
  no growth, and a rolled log shows reclaim rather than the writes that came before it.
- A window is a delta, not a trace: it names the writer and the bytes, not the calls that produced them.
- `partial` on a row means the walk hit its budget and the number is a floor. The `files` root row is
  measured on every thirtieth sample, so a writer nobody named appears there within ten minutes.
- It does not replace sections 1-6. Those say what the engine writes per turn; this says which path grows
  on the device. Read together: a `sessions` rate near 1 MB/s per capped tool result is the amplification in
  section 2, and a `cache` or `rows-spill` rate that high is a writer nobody has capped.
