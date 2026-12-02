# History-context adapter (host side)

Engine side is done (`reev-agent-core`, `histctx.rs`, default off). The host supplies the real provider.

## Wiring (one place, where `EngineConfig` is built, e.g. reev-android `inproc.rs`)

```rust
struct FtsHistory { fts: Arc<FtsIndex> }
impl reev_agent_core::HistoryContextProvider for FtsHistory {
    fn history_context(&self, q: &HistoryContextQuery) -> Option<String> {
        let ctx = self.fts.build_history_context(&HistoryContextRequest {
            query: q.query.clone(),          // latest user message, verbatim
            max_bytes: q.max_bytes as u64,   // engine: context_window * 4 * budget_pct / 100
            session_id: Some(q.session_id.clone()),
            recent: q.recent,                // default 20
        }).ok()?;                            // errors: log in the host, return None (turn runs without the block)
        Some(ctx.text).filter(|t| !t.trim().is_empty())
    }
}
cfg.history_context = Some(HistoryContextCfg::new(Arc::new(FtsHistory { fts })));
// optional: cfg.history_context.as_mut().unwrap().budget_pct = 3 (default); .recent = 20; .trigger = HistoryTrigger::OnReference (default; Always = old behaviour). Provider may override knows(session, tokens) with an FTS lookup so file/symbol names count as references.
```

## Contract
- Off unless set. Active only when `context_window` is set and the session outgrew it (spilled rows, a compaction summary, or view >= window).
- Called once per user turn on the turn's thread (blocking, read-only SELECTs; fine against the live WAL index). Keep it under ~50 ms; slow providers delay the first model request.
- Result is truncated by the engine to `max_bytes` on a char boundary (Arabic safe). It is appended as the trailing, request-only user message `[Earlier history, retrieved]` (kind `historyContext`): never stored, never in the system prompt, never before cached history. Hook on/off requests are byte-identical up to that last message.
- The index must hold the same session ids as the engine (`session_id` is passed as is). Make sure the recorder has written the turn's messages before the next turn (the block already dedupes the recent tail against `## Recent`).
- Engine event: `history.context {turnId, bytes, banner}` (shown on the wire as `session.updated` kind `history_context`).

## Banner payloads (UI)
Both arrive as `session.updated` with `payload.kind` = `context_cleared` or `history_context` and `payload.detail.banner`:
`{ id, level: "info", code, text: {ar, en}, params, dismissible: true }`. Render `text.ar` first for Arabic UI, `en` otherwise; `params` for custom wording.
- `context_cleared`: params `{cleared, tokensRemoved, reason: window|cacheCold|savingsBeatRewrite}`.
- `history_context`: params `{bytes}`.
`detail` also carries the raw event data (`turnId`, `netValue` ...).
