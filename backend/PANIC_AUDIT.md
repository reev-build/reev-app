# Panic audit: reev-agent-core (engine) + reev-agent-tools

Scope: production code paths only (everything above the first `#[cfg(test)]` module in each file).
Method: grep for `unwrap/expect/panic!/unreachable!/todo!` + manual classification of each hit.
Containment baseline: tool panics are caught by the engine's `flush_batch` JoinHandle join
(engine.rs:744, "tool panicked" fallback), so a tool-side panic degrades one tool call; an
engine-side panic kills the process (mobile: the whole app). This is also why `panic=abort`
was rejected in PERF_BUDGET.md.

## Findings by class

### 1. Mutex/RwLock poisoning (engine.rs ~110 sites, runtime.rs 8 sites) — contained cascade, biggest systemic risk
Every `lock().unwrap()` / `read().unwrap()` / `write().unwrap()` panics if the lock is
poisoned. One panic while a session lock is held poisons it; every later engine operation on
that session panics too. On Android the engine lives in the app process, so a single
originating panic becomes a permanent broken session (until restart) or a crash loop.
Recommendation (not applied — 118 mechanical edits, needs a style decision): a crate-local
`fn lock_recover(m: &Mutex<T>) -> MutexGuard<T>` using `unwrap_or_else(|e| e.into_inner())`.
Session state is self-healing on the next turn, so recovering is strictly better than
cascading. Flag for the engine owner.

### 2. NaN-driven sort panics (semantic.rs 5 sites, web.rs 2 sites) — FIXED in this delta
`partial_cmp(..).unwrap()` in sort comparators panics if any score is NaN. Local embeddings
are normalized with a zero-norm guard, but a remote embedder is external input and can return
non-finite f32s; one NaN score would panic the whole search/rerank tool call.
Fix applied: all 7 comparators now use `total_cmp` (defined for all f32, never panics).
Tests: reev-agent-tools 60 passed.

### 3. Verified-safe unwraps (left as-is, documented)
- `bash.rs:154` `child.stdout.take().expect("piped")` — `spawn()` (bash.rs:80) always sets
  `stdout(Stdio::piped())`; invariant holds at the only call site.
- `patch.rs:69` `hunks.last_mut().unwrap()` — guarded by `if hunks.is_empty() { push }` on
  the line above; unreachable.
- `web.rs:56` `parse().unwrap()` — guarded by `p.iter().all(|x| x.parse::<u8>().is_ok())`
  on the line above; unreachable.
- `prefetch.rs:246` `expect("static regex")` — compile-time constant pattern, fails at first
  run/tests if ever broken.
- `semantic.rs:841` `cache.get_mut(&root).unwrap()` — preceded by `cache.insert` when absent;
  single-threaded between the two (same MutexGuard scope); unreachable.

### 4. Out of scope
reev-protocol was not part of this audit request; its publisher/hub code has its own mutex
`unwrap()`s in the same class as finding 1.
