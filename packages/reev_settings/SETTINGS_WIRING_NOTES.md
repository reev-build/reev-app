# Settings wiring notes (host side)

Values that look settable from Settings but are not wired end to end. Read this
before adding a control: each one needs host work, and two of them would look
like they work while changing nothing.

## Context window: captured once, at build

`EngineConfig.context_window` is set exactly once, in
`crates/reev-android/src/inproc.rs:811` inside `build_production_agent`, from
`core_client.context_window(None, None)` - the saved default model's metadata
window. The hub builds that config once at start (`crates/reev-android/src/lib.rs:439`)
and nothing ever refreshes it: there is no setter, and a mid-session model
switch changes the session meta, not the config.

Auto-compaction and the history budget read only that captured value
(`engine.rs:1364`, `:1379`, `:1407`, `:1411`, `:2976`), so a session running a
model with a different window than the saved default is measured against the
default's window, or against `DEFAULT_WINDOW = 200_000` when no provider was
configured at start. The usage badge does not: `engine.rs:1495` asks for the
live window of the model in use. The app therefore shows one number and
compacts against another.

Any Settings surface that displays or changes a context window has to come
after the engine reads the per-turn window (`cfg.model.context_window(meta.model,
meta.model_selection)` first, then `cfg.context_window`, then `DEFAULT_WINDOW`).
Filed with the engine lane; do not build a control on the captured value.

## Compact threshold: never assigned, so the env override is dead

`ecfg.compact_threshold_pct` is never assigned by the host, so it stays at the
engine default of 100. `auto_compact_threshold` takes `pct_override` first
(`crates/reev-agent-core/src/compact_prompt.rs:274`), which means the
`ZCODE_MOBILE_COMPACT_THRESHOLD_PERCENT` override can never take effect on this
path: the host always passes `Some(100)`.

A "compact at N%" control needs the host to set `compact_threshold_pct`, and, if
the env override should still work, the engine to treat an unset value as unset
rather than as 100.

## Routing: hardwired to the default policy

The tier ladder is built with `RoutePolicy::default()`
(`crates/reev-android/src/inproc.rs:452`, captured at `:807`), and the ladder
reads that captured policy at call time (`crates/reev-agent-models/src/tier_ladder.rs:40`).
`cheap_model` and `hard_model` are both `None` in the default
(`crates/reev-agent-models/src/routing.rs:32`), so "retry stronger" always
climbs by catalog order.

A cheap/hard model control needs the policy to reach the host from settings and
the ladder to read it live, not from the snapshot taken at build.

## Why this file exists

Each of the three is harmless today only because no control exists. The day a
control is added, the wire has to be built at the same time: a setting that
reaches a snapshot, or an engine field nobody assigns, looks like a working
feature and changes nothing.
