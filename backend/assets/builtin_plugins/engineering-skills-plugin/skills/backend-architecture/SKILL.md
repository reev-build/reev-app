---
name: backend-architecture
description: Design backend systems with explicit owners, contracts, and failure modes — service layering, state ownership, transactions, idempotency, and queue/event ordering. Use when designing a new backend, service, or data layer, or when a backend is growing tangled.
---

# Backend Architecture

## Layering rule: dependencies point one way

```
transport (HTTP/RPC/WS handlers)   ← parse, validate, authorize
  → domain services                ← business rules, one owner per fact
    → repositories / ports         ← persistence interface only
      → adapters (DB, FS, network) ← implementation details
```

- Transport layers never see SQL, file paths, or ORM entities — they see typed DTOs.
- Services depend on **ports** (interfaces), not concrete adapters; inject implementations at composition root.
- Cross-module imports go through declared public entrypoints only. Enforce with an architecture check, not hope.

## State ownership: one owner per fact

Before adding any table, file, cache, or in-memory map, answer: **who is the single writer?** If two components can write the same fact, you already have a race. Rules:

- Persistent store (SQL/SQLite) is the source of truth; caches are derived and must have invalidation tied to the write path.
- In-process memory is a cache, never the owner, if the process can restart.
- Concurrent writers to one row need either a transaction (`BEGIN IMMEDIATE`) or a lease/claim column — not retry-and-hope.

## Contracts and validation

- Every trust boundary (HTTP body, message queue, socket frame, env) gets a runtime schema (zod) — types alone do not survive bad input.
- Protocol changes: strict types + validation + a version; old clients must fail closed with a readable error, not corrupt state.

## Async, idempotency, ordering

- Every queued/scheduled job defines: what happens if it runs twice (idempotency key), what happens if it never runs (visibility timeout / misfire policy), and what ordering it assumes.
- Events between owners carry a sequence number or timestamp that consumers validate; resync must be possible from durable state, not from memory.
- Timeouts are the last resort, not the synchronization mechanism. If two things must be ordered, make the ordering explicit in the data (a status column, a claim), never "usually fast enough".

## Failure modes first

For each new external dependency, write down before coding: what it failing (a) at call time, (b) after accepting work, (c) during recovery does to user-visible state. Rollback paths must exist for multi-step writes (staged directory + rename, transactional outbox, or compensating action).

## Checklist

- [ ] Every fact has one owner; every cache has an invalidation path.
- [ ] Trust boundaries validated at runtime; failures produce typed, actionable errors.
- [ ] Multi-step writes are atomic or rollback-able; retried jobs are idempotent.
- [ ] No layer reaches past a public entrypoint; architecture check passes.
- [ ] A test exists that would catch the most likely race or lost-write for this feature.
