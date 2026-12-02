# Engine-facing history context (`build_history_context`)

Read-only API on `FtsIndex` that builds the compact context block the engine
agent prepends to a turn. One call per turn; no writes, no migrations, safe
to call from the engine lane directly.

## Call shape

```rust
let ctx = fts.build_history_context(&HistoryContextRequest {
    query: latest_user_turn_text,   // the user's newest message, verbatim
    max_bytes: budget,              // bytes you reserve for history in the prompt
    session_id: Some(active_session),  // None = tail across all sessions
    recent: 20,                     // tail candidates before the budget cut
})?;
```

- `query`: use the latest user turn as-is. Empty string = recency tail only
  (no retrieval section).
- `max_bytes`: reserve from your context window. Rough token estimate:
  bytes / 4 for Latin, less for Arabic. Measured behavior at 2-8 KiB budgets:
  recall 1.0 of labelled facts vs 0-0.10 for a plain windowed tail
  (docs/bandwidth-rnd.md section a2).
- `recent`: how many newest messages the tail may hold. The tail is capped
  at `max_bytes / 2`; with a tight budget fewer are kept (newest win).

## Returned block

```
## Recent
[session title #seq role] message text
...
## Related history
[session title #seq role] matching excerpt
...
```

- `## Recent`: the tail, oldest first. A single first message may exceed its
  share so the block is never empty.
- `## Related history`: FTS hits in rank order, packed until the budget runs
  out. Omitted when the query is empty or nothing matches.
- A message in both appears once, under `## Recent` (dedupe by message_id).
- `HistoryContext` also reports `bytes`, `recent_included`, `hits_included`,
  `hits_scanned`, and `included_ids` (message ids in render order) so the
  caller can dedupe against context it already holds or log what was sent.

## Contract notes

- Read-only: it runs SELECTs only; call it on the live index while the
  recorder writes (WAL allows concurrent readers).
- Deterministic format: the `[title #seq role]` prefix is stable, so the
  engine can parse or cite lines back to `session_id` + `seq` if needed.
- The budget split (tail <= 50%) is a built-in default, not from the TS
  source; tune by changing the request, not the index.
