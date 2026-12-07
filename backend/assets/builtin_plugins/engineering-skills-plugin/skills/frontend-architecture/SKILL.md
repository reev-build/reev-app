---
name: frontend-architecture
description: Structure frontend applications for long-term maintainability — feature-first folders, state ownership, data-fetching boundaries, routing, and rendering strategy. Use when designing a new frontend project, refactoring a tangled UI codebase, or deciding where code belongs.
---

# Frontend Architecture

## Decide before writing: where does each kind of state live?

State taxonomy (in order of preference — always pick the highest possible):

1. **URL state** (route, query params, selected tab) — belongs in the router; shareable and back-button-safe.
2. **Server state** (data fetched from an API) — owned by a data layer (React Query / SWR / RPC store), never copied into local state.
3. **Global client state** (theme, session, feature flags) — one store per domain (Zustand/Redux), each with a single owner and no mirrored copies.
4. **Component-local state** (open dropdown, draft input) — `useState`; do not lift unless two components genuinely need it.

Anti-pattern that kills codebases: duplicating server data into a global store "for convenience". One owner per fact; derive the rest.

## Feature-first folder structure

```
src/
  app/            # wiring: router, providers, DI
  features/
    <feature>/
      components/   # UI pieces only this feature renders
      hooks/
      store/        # only if the feature owns global state
      index.ts      # public entry; siblings never reach past it
  components/     # shared, presentation-only primitives
  lib/            # platform-agnostic helpers
  styles/
```

Rule: `features/*` may import from `components/`, `lib/`, and its own tree — never from another feature's internals (only its `index.ts`).

## Data flow boundaries

- UI components call **hooks**, hooks call the transport (RPC/API client). Components never touch `window`, raw `fetch`, or transport internals directly.
- Every cross-platform difference (desktop/web/mobile) enters through one injected platform interface, selected once at the shell level.
- Optimistic updates live next to their server-state owner, with an explicit rollback path.

## Rendering strategy

- Default to the cheapest that works: server-render the shell, hydrate islands that need interactivity.
- Virtualize lists that can exceed ~100 rows; window large documents.
- Split bundles by route, not by component. Measure before code-splitting shared UI (fragmentation can regress TTI — see the recharts/lazy-split lesson).
- Keep expensive work (syntax highlighting, diffing, markdown) in workers or deferred queues, off the main thread.

## Checklist before calling the structure done

- [ ] Each piece of state has exactly one owner; no mirrored fields.
- [ ] No component imports transport/config directly — always through the injected interface.
- [ ] Feature folders have single public entries; no cross-feature deep imports.
- [ ] Dependencies point inward (UI → hooks → transport), no cycles.
- [ ] There is a runnable type/lint boundary check (architecture lint or import rules) that would catch violations.
