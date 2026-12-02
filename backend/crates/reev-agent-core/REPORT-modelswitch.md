# Mid-run model switching (engine side)

## Rule
A model change while a turn is running is a pending switch. It is stored in SessionMeta (persisted), and applied at the next response boundary: before the next model request is built (after the in-flight response and its tool calls finish), at turn end, on idle, or on reconcile. Never mid-stream, never mid-tool-call. Applying a switch resets the provider prefix cache (`cacheReset: true`).

## RPC
- `session/setModel {sessionId, model|modelSelection, clientSwitchId?, propagateToSubagents?}` -> `{session, modelSwitch}`. Idle: applied now. Running: queued. Refused (INVALID_PARAMS, "model not available: ...") when the entitlement gate says no.
- `session/modelState {sessionId, clientSwitchSeq?}` -> `modelSwitch` object (below) + `appliedOnReconcile`, `clientStale` (when clientSwitchSeq given), `subagents:[{sessionId,...state}]`. On an idle session a pending switch is applied here (boundary `reconnect`).
- `session/cancelModelSwitch {sessionId, switchId?}` -> state. A different switchId cancels nothing.
- State object: `{active:{model,modelSelection}, pending:{switchId,to,queuedAt,clientSwitchId,origin}|null, switchSeq, running}`.
- `state/updated` payload gains `pendingModel:{switchId,model}|null`.

## Events (session events; also `session.updated` kind `model_switchQueued` etc. on the wire)
- `model.switchQueued {switchId, from, to, clientSwitchId, supersedes, appliesAt:"nextResponseBoundary", subagents:{policy:"pinned"|"propagate", inFlight:[ids], propagatedTo:[ids]}}`
- `model.switchApplied {switchId, from, to, boundary:"idle"|"step"|"turnEnd"|"reconnect", queuedAt, origin:"user"|"parent", cacheReset:true}` (followed by `config.changed` + state/updated)
- `model.switchFailed {switchId?, stage:"queue"|"apply", code:"unentitled", reason, to, stillActive?}`
- `model.switchCancelled {switchId, reason:"reverted"|"cancelled"}`
- `model.switchSuperseded {switchId, reason, by}`

## Edge cases
1. Switch while idle: applied at once, only `switchApplied` (boundary idle).
2. During streaming or a tool call: queued; the current response and tools finish on the old model; the next step uses the new one.
3. Last step of a turn (no next request): applied at turnEnd. Race (turn ends between check and store): applied immediately after.
4. Double switch before the boundary: last wins; earlier gets `switchSuperseded`.
5. Switch back to the active model: pending dropped, `switchCancelled(reverted)`.
6. Unentitled at request: refused, `switchFailed(stage queue)`, nothing pending. Entitlement lost while waiting: `switchFailed(stage apply)`, old model kept, pending cleared. (Gate = `EngineConfig.model_gate`, closure `(model, selection) -> Result<(), reason>`; the host wires it to the account entitlement check.)
7. Offline / dropped connection: the engine owns the pending state, so it survives. Client resends with the same `clientSwitchId` are no-ops (last 16 ids remembered, also after apply). After reconnect call `session/modelState` (with `clientSwitchSeq`) and replay `session/events` from last seq.
8. App/process restart with a pending switch: persisted in meta; applied at the next turn's first step, or at `modelState` reconcile if idle.
9. Subagents: in-flight children keep their pinned model (policy `pinned`) and the event says so with their ids. `propagateToSubagents:true` queues the same switch on each running child, applied at the child's own boundary (`origin:"parent"`). Children spawned later start on the parent's current active model. Parent pending switches are not inherited.
10. Compaction: uses whichever model is active when it runs.
Not covered: rolling back after the provider rejects the first request on the new model (the existing fallback_for path handles provider fallback).
