# reev-protocol

REEV v4 typed, versioned protocol layer (Rust). JSON text messages over WebSocket.

## Modules
lib, limits, binary, wire (frame envelope + chunks), codec, assembler (wire assembler state machine),
frame, apply (snapshot/delta apply), command (35 command types), handshake (hello/initialize, version check),
rpc, ws (server transport).

## Handshake
1. Client opens WS (bearer token in header, Origin/Host allow-listed, loopback bind).
2. Client calls `hello`; server returns protocol version + supported versions + capabilities.
3. Client calls `initialize` with ClientHello. Unsupported version -> `fault.connection.versionMismatch` (with supportedVersions); malformed -> `fault.connection.invalidHello`.

## Deviations from the reference
- 35 command types (spec text says 36; matches TS source).
- Physical budget = NDJSON-equivalent size (`EnvelopeBytes::reev_carrier()`), no relay carrier.
- Snapshot types identity/rows/window; nested state stays JSON values with presence/type checks.
- Binary IPC and VQL dropped; binary WS frames close the connection; 1 MiB message cap.
- toolCallRow/toolOutput rows in accept-reject.json skipped (tool renderer layer).

## Server (publisher + hub)
`publisher` is the pure per-session state machine (resume/snapshot decision with the retention floor, two-phase reserve/commit/abort,
per-subscriber buffer with overflow -> online snapshot, revision bump + `state.updated.revision`, 60-row tail snapshot, rowsRange,
command inbox: idempotency, sessionNotFound, CAS epoch-before-revision, staleTarget, 512-entry LRU). `hub` (feature `ws`) serves it.
Methods: `v4/conversation/{subscribe,resync,unsubscribe,rowsRange}`, `v4/command`, `v4/commands/query`,
`v4/attachment/{begin,chunk,commit,abort}`, and the REEV-specific `reev/workspace/searchFiles`,
`reev/workspace/list` and `reev/project/list` (local-only inventory from `HubConfig.workspaces`/`projects`;
no configured workspaces = one default from the first allowed root, else the working directory).
Strict TS shapes by default. `HubConfig.legacy_client_shapes` additionally accepts the first Dart client's invented shapes (example server default; `REEV_E2E_STRICT=1` turns it off).
Strict shapes: subscribe -> `{ack}`; resync needs `base` (null allowed) -> `{ack}`; unsubscribe `{topic,subscriptionId}` -> `{}`;
rowsRange `{sessionId,beforeRowId?,limit}` -> `{rows,atSeq,atRevision,atLogEpoch,hasMore}`; command params are the bare envelope and
rejected/stale/duplicate/failed come back as ACKs, not RPC errors; not-owned is `fault.subscription.notOwned`.
`connectionId` in attachment params is stripped by the transport (trusted key); uploads are scoped to the real connection.
Attachment limits: 16 concurrent, 64 MiB staged, 5 min TTL, 512 KiB decoded chunk, 64 chunks, 20 MiB total, sha256 verified at commit.
REEV-defined upload faults: `fault.attachment.{uploadNotFound,uploadConflict,tooManyUploads,chunkOutOfRange,chunkOutOfOrder,sizeMismatch,stagedBytesExceeded,incomplete,checksumMismatch}`.
File search: params `{rootPath,workspaceIdentity?,query,limit?,refresh?}` -> `{entries:[{name,path,relativePath,type}]}`; original scorer and
built-in ignore list, 60 s index TTL, cap 1000; `HubConfig.allowed_roots` allow-list (default deny, `fault.fs.rootNotAllowed`); `.zcodeignore`/`.gitignore` parsing not mirrored.

## Reconnect backoff (`backoff.rs`)
Mirrors the original client constants (`conversationProjectionStore.ts:38`, `sessionsIndexStore.ts:37-41`), replacing the unsourced 0/1/2/5/10/30 s table:
conversation 250/1000/3000/8000 ms then error; sessions-index transient subscribe 250/1000/3000 ms; sessions-index error recovery 5/15/60 s (unbounded, capped at last);
sessions-index restart: 0 ms first, then 100*2^(n-1) ms capped 5000, burst reset after 30 s.

## Not covered
sessions-index and workspace-config topic frames, workflow-runs typing, `v4/attachment/read`, real command execution beyond `DefaultExecutor`
(sendText appends rows; other commands settle failed `fault.command.notImplemented`), NDJSON host-to-CLI client, persistent attachment store.

## Tests
`cargo test -p reev-protocol`: lib 24 (backoff 3, publisher 12, attachments 5, fsearch 4), golden_wire 4, hub_e2e 10, oracles 22, sync 8, ws_e2e 3 = 71.
Dart: `REEV_FIXTURES=<crate>/tests/fixtures REEV_E2E_SERVER=target/debug/examples/dart_e2e_server dart test test/ws` (32/34 pass; see report).
