# Speculative and parallel tool execution (delta L): measured benefit and rollback guarantees

Measurement honesty: every number below comes from `crates/reev-agent-tools/examples/spec_bench.rs`
- scripted tool-call traces replayed through `reev_agent_core::testing::ScriptedModel`, executed by
the REAL engine and the REAL fs/search/bash tools against a temp repo (40 files x 64KB) on an
x86_64 host, release build, median of 7 reps. No model latency (delay_ms=0) unless noted.
`op_delay_ms > 0` rows inject a SIMULATED per-op latency for parallel-safe ops (a stand-in for
device flash and remote/network tools); those rows are simulation, not measurement. Nothing here
was measured on a real agent session or a device.

## Mechanisms under test (delta L)

- **Parallel-safe batching**: consecutive calls that the tool layer classifies as read-only /
  side-effect-free (`ToolKind::Read | ToolKind::Network`) and that pass the permission check run
  concurrently in one batch; results are recorded in call order.
- **Speculative prefetch**: a completed call's result is mined for likely next reads (re-read
  after Write/Edit; the file named by a compiler/test error); a single background worker warms a
  byte-capped LRU. Read serves from the cache only when the entry validates against the file's
  current (length, mtime). Write/Edit write through, so post-edit re-reads are always fresh.

## Traces

- **read-heavy** ("find and fix the validation bug"): Glob + 2xGrep, then 6 Reads, then 2 Reads +
  Grep, one Edit, one build. 14 calls, 12 of them parallel-safe in 3 batches.
- **write-heavy** ("add retry to the client"): 2 Reads, then interleaved Write/Edit pairs, a
  failing build whose error names an untouched file, a Read of that file, a fix, a rebuild.
  10 calls, 2 parallel-safe neighbours.

## Results (turn wall time, median ms; serial = both features off, full = delta L)

| trace | per-op latency | serial | parallel only | full | serial -> full |
|---|---|---|---|---|---|
| read | real (warm page cache) | 83.4 | 81.2 | 80.0 | 1.04x (noise) |
| write | real (warm page cache) | 125.4 | 132.8 | 125.5 | ~1.0x (noise) |
| read | 10ms simulated | 192.2 | 114.6 | 112.1 | 1.71x |
| write | 10ms simulated | 155.3 | 146.0 | 136.6 | 1.14x |
| read | 100ms simulated | 1181.2 | 390.7 | 381.0 | 3.10x |
| write | 100ms simulated | 426.8 | 330.7 | 227.3 | 1.88x |

Reading the table:

1. **On a warm host, neither feature moves wall time** (top two rows; differences are within
   rep-to-rep noise). Tool I/O is ~1% of turn wall there; engine per-step overhead dominates.
   Any benefit claim must be scoped to slow-op regimes: device flash, cold caches, network tools.
2. **Batching benefit scales with per-op latency and batchable share.** The read-heavy trace has
   12/14 calls in 3 batches: 1.7x at 10ms/op, 3.1x at 100ms/op. The write-heavy trace has one
   batchable pair: 1.1x / 1.3x from batching alone. Mutating calls serialize by design; this is
   the correctness constraint, not a missed optimization.
3. **Prefetch adds a further, separable win when the hinted file is not already cache-warm.**
   In the write-heavy trace the build error names a file the model has not opened; the background
   worker warms it while the model composes the next step, and the Read then skips the disk:
   full vs parallel-only is one op latency (100ms row: 330.7 -> 227.3; 10ms row: 146.0 -> 136.6).
   Counter evidence from the bench: hints 3, enqueued 3, hits 1, stale 0 (full arm; other arms 0
   hits). When the hinted file was already write-through-warm (an earlier version of the trace),
   the speculative hit count was 0 and the hint was redundant: prefetch only pays for files the
   turn has not already touched.
4. **Model latency bounds the end-to-end share.** With 200ms of simulated model time per event,
   the same write-heavy turn takes ~2.5s wall in every arm; the ~200ms tool-path saving is real
   but single-digit percent end-to-end. The features matter most where op latency is high or the
   model is fast.

## Rollback guarantees (what speculation may and may not do)

1. **Permission before scheduling.** Every call, batched or not, executes only after the
   permission layer returns Allow; Deny/Ask are never bypassed by speculation.
2. **Only side-effect-free calls run speculatively or concurrently.** The parallel-safe class is
   `ToolKind::Read | ToolKind::Network`; mutating calls always flush the batch and run alone, in
   call order.
3. **The runaway-loop guard refuses before batching**, so a blocked call never partially runs.
4. **Prefetched bytes are validated at serve time** against (length, mtime); a file that changed
   after warming is a miss, the stale entry is dropped, and the read falls through to disk.
   Stale serves are a counted error (0 in all bench arms).
5. **Prefetch output never enters conversation history.** A prefetch miss costs one background
   disk read and nothing else; there is no speculative context to retract.
6. **Write/Edit write through** to the same cache, so a post-edit re-read sees the new content,
   never the pre-edit bytes.
7. **Batch results are recorded in call order** regardless of completion order, so history is
   identical to the serial run; interruption mid-batch fills the remaining results with an
   "interrupted" marker rather than leaving holes.

## Reproduce

```
cargo run --release -p reev-agent-tools --example spec_bench            # real ops
OP_DELAY_MS=10,100 cargo run --release -p reev-agent-tools --example spec_bench
DELAY_MS=200 OP_DELAY_MS=100 TRACE=write cargo run --release -p reev-agent-tools --example spec_bench
```

Known limits: two traces, one host, tmpfs-backed temp files; the parallel-safe class contains no
true remote tool in this bench (no HTTP stack is linked into the example), so the 100ms rows are
the honest proxy for network tools; device numbers belong to the Phase 3 soak plan.
