# Overlay 34 — delta 4: RunHost + FillHost (holes read/fill service)

Base: merged-76 (2d59511da2f6), reconciled against landed delta 3 (overlay94: `Engine::hole`/`fill_hole`, journal `update_run_script`, `hole-reached`/`hole-filled`, parked-set projection) and delta 2's facade (fills go through `engine.fill_hole(HoleFill)`).

## Files

- `crates/reev-workflow/src/run_host.rs` (new): `RunHost` trait (`get_task` -> `RunSnapshot`, `get_script`, `fill_hole(FillHoleRequest)` -> `FillHoleOutcome`) + `HoleRunHost` over the `HoleRunBackend` seam. The fill service: waiting check from the projected snapshot, `plan_fill` (splice + compile + site-id stability), rule-9012 check on the fill's added diagnostics (fill coordinates), the service-side "old spec ids subset of new" validation, then builds `engine_holes::HoleFill` (`code` = body, effective `script_text`/`script_hash`, merged `ask_specs`, lexical `site_phases`, `phase_names`, open-hole indexes, `filled_by`) and hands it to the backend. All four refusals per `dynamic-workflow-run-hole.port.ts`.
- `crates/reev-workflow/src/lib.rs`: `pub mod run_host;` added (the `engine_holes` line is delta 3's, kept for a clean overwrite).
- `crates/reev-agent-tools/src/fill_host.rs` (new): `FillHost` adapts any `RunHost` to the tools crate's `FillHolePort` (snapshot/request/result conversion incl. optional `before`/`after`).
- `crates/reev-agent-tools/src/lib.rs`: `pub mod fill_host;`.
- `crates/reev-agent-tools/src/workflow_fill.rs`: aligned to the port — `FillDiagnostic.code: i64` required, `RunHole` gained optional `line`/`before`/`after`.

NOT included (already landed, copied into my tree only to compile/test against): `hole.rs` (holes1b), `engine.rs` / `engine_holes.rs` / `journal.rs` / `tests/holes_engine.rs` (overlay94). Untouched per scope: `script/driver.rs`, `qjs.rs`, `engine.rs`.

## Seam (deltas 2/3 landed, no longer marked in-flight)

- `hole_entries(run, types, meta)` -> `Engine::hole_entries` (journal events + parked registry).
- `commit_fill(run, HoleFill)` -> draft rewrite/mint + `Engine::fill_hole`; `CommitRejection::{NotWaiting, Settled}` map the engine's `FillHoleResult` back to `hole_not_waiting`, `Fault` to `fill_ids_unstable`.
- `ask_specs(run)` reads the run's current table for the subset check; old specs stay authoritative, body sites scanned statically (strip lowering's `typed_asks` + `interface_schema`, exact (line,col) match to ask sites).
- The request's `toolCallId` has no field on the engine's `hole-filled` event; the tool row owns it.

## Tests

- `reev-workflow --lib`: 52 passed, 0 failed (run_host: 10, incl. typed-ask schema in body, lost-spec host fault, commit-rejection mapping, tail-hole indexes).
- `reev-workflow --test holes_engine` (delta 3's tests in my tree): 8 passed.
- `reev-agent-tools --lib`: 323 passed, 0 failed (fill_host 3, workflow_fill 11).
- `cargo check -p reev-workflow --no-default-features`: clean (3 pre-existing warnings, none from new files).
- NDK r26d aarch64 check (`reev-workflow` + `reev-agent-tools`, no-default-features): passes.

## Open points

- `dynamic-workflow-run.port.ts` (main port) was not in the refs bundle; snapshot beyond `holes` is inferred from `workflow_fill.rs`.
- `FRONT_END_DIAGNOSTIC_CODE = 9000` placeholder for lexer diagnostics until the front end reports its own codes; 9012 keeps 9012. Matches holes2b's documented lexer-front-end gap.
- `site_phases` rule: a site's phase is the last `phase()` marker or hole name before it in source order; sites before any marker get no entry (engine falls back to its current phase).
