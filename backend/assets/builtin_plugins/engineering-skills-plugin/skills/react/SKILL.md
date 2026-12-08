---
name: react
description: React-specific engineering — rendering model, hooks correctness, state management with Zustand/Context, Suspense and virtualization pitfalls, and common bug patterns (stale closures, effect loops, identity churn). Use when writing or debugging React components, hooks, or stores.
---

# React

## The rendering model: components are functions of data

A re-render is not a bug; a slow re-render is. Two questions resolve most React issues:

1. **What data does this subtree depend on?** Subscribe to exactly that (selector), not the whole store.
2. **What identity does that data have?** New object/array/function references created during render defeat memoization and re-run every consumer.

## Stale closure and effect discipline

- `useEffect` runs after commit — anything it reads from a closure can be stale on the next run. Prefer reading state inside the effect via `setState(updater)` or refs over listing exotic deps.
- An effect that sets state it also depends on is a loop. Break it by deriving during render (the value is a pure function of state → compute in render or `useMemo`, no effect at all).
- Event handlers passed to native listeners: keep them in refs if they change every render; re-registering listeners per render leaks and thrashes.
- Cleanup is not optional for anything that subscribes (listeners, timers, observers, sockets).

## State: one owner, minimal footprint

- Zustand: select narrow fields — `useStore(s => s.value)`, never `useStore()` without a selector for non-trivial stores; every whole-store subscriber re-renders on any change.
- Server data never gets copied into component state. Subscribe where it lives.
- Guard against sync loops (remote ↔ local mirrors): apply remote values only when the local source is not the originator of the write; compare before setting.
- For optimistic UI: apply the overlay, await the owner's write, replace or roll back — never leave two sources the reader must reconcile.

## Lists and virtualization

- Keys: stable IDs, never index, when rows reorder or delete.
- Virtualized rows must have stable heights or measured heights with `contain-intrinsic-size`; returning to a row whose estimate changed = visible position jumps. Re-measure once, cache the real height.
- Do not swap a row's content representation after mount (raw → rich upgrade) if it changes layout — the height change mid-scroll causes jumps. Render the same shape from first paint.

## Suspense / lazy / concurrent pitfalls

- `React.lazy` is for route-level or genuinely heavy subtrees; measure — over-splitting adds request waterfalls.
- A suspending component needs a fallback that occupies the same layout, or the page will jump when it resolves.
- Strict Mode double-invokes effects in dev — cleanup must be idempotent or dev will show phantom behavior that never happens in prod (note it in tests rather than "fixing" Strict Mode).

## TypeScript-era gotchas

- Props identity: inline object/array literals in props defeat `memo`. Hoist or memoize them.
- `children` vs render-props vs hooks: prefer hooks — they subscribe the smallest component.
- Refs in dependency arrays: `ref.current` is not reactive; never list it as a dep. If timing matters, subscribe to the event that changes it.
