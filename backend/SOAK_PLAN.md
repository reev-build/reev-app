# Soak / stress test plan: hub + publisher

Honesty note: everything in Phase 1 is host-simulated load (loopback WebSocket, scripted
rows, no model, no mobile client). It measures the hub/publisher/transport path only.
Phases 2-3 need real engine sessions and a device; nothing here claims end-to-end app
behavior yet.

## Phase 1 - host-only (this delta: crates/reev-protocol/examples/stress_hub.rs)

Scenario A - burst: RATE=1000 rows/s for 20s into one session, 4 steady subscribers.
Scenario B - reconnect storm: during a further 10s of burst, 3 flappers x 30 cycles of
connect / handshake / subscribe / first-frame / drop, alternating resume-from-base and
fresh-snapshot.
Scenario C - spill variant: SPILL_DIR set, resident_row_cap=2000 active.
Scenario D - slow consumer: one subscriber reading 1 msg/200ms during a 1000 rows/s burst.
Scenario E - big rows: 100KB rows at 50 rows/s, forcing multi-fragment frames.

Measured (x86_64 host, release profile, 30k rows burst):
- sustained 1002 rows/s (target 1000), all 4 subs received all 601 frames, 25.8MB total
- drain after last ingest <= 0.5s (poll resolution); 0 seq gaps on every subscriber
- 90 flap cycles: 48 snapshots (45 forced-fresh + 3 first-connects), 42 resumes, 0 errors,
  avg catch-up 44-63ms (connect+handshake+subscribe+first frame, loopback)
- snapshot size stable ~12.0KB (tail window 60 rows) regardless of history length
- RSS: 5.2 -> 88.2MB uncapped (30k rows resident); 5.7 -> 32.7MB with cap 2000 + spill
  (28,000 rows in a 4.8MB JSONL); identical frame delivery both ways

Measured - slow consumer (10k rows at 1004 rows/s, 4 normal subs + 1 at 5 reads/s):
- normal subs unaffected: all reached final seq, 0 gaps, drain <= 0.5s
- slow sub received 63/201 frames during the run, no disconnect, no publisher-side
  snapshot fallback: FINDING - the hub-to-connection channel is an UNBOUNDED mpsc queue
  (hub.rs unbounded_channel), so a stalled client grows hub memory instead of triggering
  the publisher's bounded-buffer snapshot fallback. At this row profile the backlog is
  ~160KB/s per stalled connection (~10MB/min). No bound exists; flagged for the transport
  lane (options: bounded channel + drop-to-snapshot, or per-conn queued-bytes cap).
- run RSS 6.7 -> 22.8MB (10k rows resident + ~1.5MB queued outbound)

Measured - big rows (300 rows x 100KB at 43 rows/s achieved, 4 subs):
- every logical frame fragmented (24 frames -> 188 physical pieces, ~750KB physical budget),
  all 24 reassembled on all 4 subs, 0 gaps, wire bytes 187MB total (base64 +33%)
- RSS 6.6 -> 119.6MB peak-end (codec copies of ~35MB logical payload per sub + ingest)
- note: fragmented frames carry no toSeq, so clients track progress by reassembly, not seq;
  the harness exits drain on 3s quiet after ingest end

Pass criteria (regression gate): rate >= 950 rows/s, flap_errors == 0, every steady sub
reaches final seq, snapshot bytes bounded by tail window (not history length), 0 gaps.

Remaining Phase 1 gaps (deliberate): single session, uniform row sizes within a scenario,
no network loss/latency (loopback).

## Phase 2 - host soak (needs a scripted engine driver, not built)

- 8h soak: 1 row/s steady + hourly 1000 rows/s x 60s bursts; watch RSS slope (leak check:
  RSS/row must stay flat after warm-up), log/retention trim correctness, seq continuity.
- Multi-session: 20 concurrent sessions x 100 rows/s; per-session isolation of seq/epoch.
- Slow consumer: one subscriber reading at 1/10 rate - DONE (scenario D): no snapshot
  fallback exists on this path; the unbounded outbound queue is the finding to fix.
- Fragmentation stress: rows of 100KB+ - DONE (scenario E): 188 fragments, all reassembled.
- Kill/recover: SIGKILL hub mid-burst, restart, verify FileStore-backed sessions rehydrate
  and resume from persisted state (needs the hub's provider wired to the real store).

## Phase 2 driver - built (crates/reev-protocol/examples/soak_engine.rs)

Scripted engine driver: a real `Engine` (MemStore, FakeTools) runs N sessions with a generated model (3 echo tool
calls then an end-of-turn text, loop), each engine notification is ingested as a row into the hub, and loopback WS
readers consume it: normal readers, one slow reader, and a stalled reader that subscribes and never reads (stress D).
Honesty: loopback, no real model or radio; rows are a projection of notifications, not the production V4Bridge mapping.

```
DURATION_S=60 SESSIONS=2 SPILL_DIR=/tmp/spl cargo run --release -p reev-protocol --example soak_engine
STALL_SUBS=0 SLOW_SUBS=0 SUBS=0 ...     # engine + hub baseline, no readers
BURST_EVERY_S=3600 BURST_S=60 DURATION_S=28800 TURN_GAP_MS=500 ...   # the 8h soak with hourly bursts
FLAPPERS=3 ...                           # reconnect storm during the soak
```
STATE_FILE=/tmp/soak.state appends a JSON line per sample and makes the run resumable: restart the same command after a crash or sandbox restart and it continues the time axis for the remaining DURATION_S as a new segment (RSS restarts from zero, so slope and bytes/row are per segment and only the last is gated; `restarts` is reported). Delete the file for a fresh run.
One JSON line out; exit code 1 if the gate fails. Gate: no ingest errors; every normal reader reaches its session's
final seq; marginal RSS per row after warm-up under RSS_BYTES_PER_ROW (4096 uncapped, 256 with SPILL_DIR); peak RSS under
RSS_BUDGET_MB; stalled readers reported (`stalled_closed_by_hub`). Re-run unchanged on merged-27 and merged-28 to compare stress D.

First host numbers (merged-27, 25 s runs, SPILL_DIR set, 1 session unless noted):
- no readers: ~1900 rows/s, 2.3 KB RSS/row. Two normal readers: ~1600 rows/s, 3.0 KB/row. Plus one stalled reader: ~630 rows/s, 4.1 KB/row, stalled reader closed by the hub.
- 2 sessions, readers incl. stalled and slow: 6.3 KB RSS/row with spill (30 KB/row without), gate FAILS the 256 B/row spill cap.
- Reading: RSS growth is mostly outside the capped outbound queue (it is there with no readers). Candidates, NOT yet diagnosed: engine MemStore history, publisher log, notification payload clones. The ingest rate drop with a stalled reader is also undiagnosed (resync snapshots or lock contention in hub.ingest?). 25 s is too short to separate warm-up from leak; the 8 h run is the real test.

## Phase 3 - device (needs Android build + a physical target, not built)

- Real app, real engine session producing rows from a scripted 30-min agent task; adb
  dumpsys meminfo sampled every 30s; cold-start and RSS vs the PERF_BUDGET caps.
- Network chaos: airplane-mode flaps and 3g throttling during streaming; verify resume
  (not snapshot) dominates and no duplicate rows on the client.
- aarch64 .so size + cold-start measurement (NDK required; see PERF_BUDGET future work).

## How to run Phase 1

```
cargo run --release -p reev-protocol --example stress_hub           # burst: 1000 rows/s, 20s+10s storm
SCENARIO=slow cargo run --release -p reev-protocol --example stress_hub
SCENARIO=bigrows ROW_BYTES=200000 cargo run --release -p reev-protocol --example stress_hub
SPILL_DIR=/tmp/spill cargo run --release -p reev-protocol --example stress_hub
RATE=2000 SUBS=8 FLAPS=60 cargo run --release -p reev-protocol --example stress_hub
```
