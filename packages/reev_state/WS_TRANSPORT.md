# WebSocket transport (v4)
Files: lib/src/ws/{wire_assembler,reev_ws_client,ws_conversation_transport,ws_channel}.dart, lib/reev_ws_io.dart (dart:io connector, separate so the core stays Flutter/web-safe).
Tests: test/ws/ws_unit_test.dart (fixtures, fake socket), test/ws/ws_e2e_test.dart (live Rust server).
Run e2e: cd reev && cargo build -p reev-protocol --example dart_e2e_server; cd packages/reev_state && REEV_E2E_SERVER=<repo>/reev/target/debug/examples/dart_e2e_server dart test
Server-side harness: crates/reev-protocol/examples/dart_e2e_server.rs (implements subscribe/resync/unsubscribe/rowsRange/command, which the crate leaves to the app Handler).
Package edits: ConversationFrame.delivery, SignalingTransport/TransportSignal (transport.dart), signal handling in ConversationRepository, frame delivery-kind routing.

## Composer command channel (composer_commands.dart)
`ReevComposerCommands`: sendText (createSession when sessionId is null), stop (expectedForegroundExecutionId), searchFiles (relativePath, one refresh retry), chunked sha256 upload (begin/chunk/commit/abort, 512 KiB chunks, 64 chunks, 20 MiB, 16 concurrent). Wire shapes follow the TS v4 gateway ground truth; the searchFiles method name (`reev/workspace/searchFiles`, result {entries}) was confirmed by the publisher track.
Adapter to ComposerPort: reev_composer_patch/lib/src/ws_port.dart (uncompiled, no Flutter SDK here).

## TS-authority corrections (4:44)
- CAS-less commands that are in the CAS list (e.g. editQueueItem) get a rejected ACK, not an RPC error. `stop` is NOT a CAS command (payload only expectedForegroundExecutionId?); it sends no base.
- resync no longer sends `forceSnapshot` (base:null means snapshot). Snapshot revision is tracked from `state.updated.revision`.

## Draft-session prewarm (spec)
Wire: command `createSession`, envelope `sessionId: null`, payload `{workspaceId, sessionId}` and NO `firstInput`
(client-chosen `sessionId`, so no ACK field is relied on). `ReevComposerCommands.prewarmSession(workspaceId:, sessionId?)`
returns the id. Shell flow: on opening a draft task call prewarmSession once (persist the id with the draft),
subscribe to the session, route uploads with that sessionId, and send the first message as a normal `sendText`
on that session (not createSession+firstInput). Retry after a lost connection with the same sessionId and commandId.
ASSUMPTION to confirm with the publisher: createSession without firstInput is accepted and honors payload.sessionId.
Fallback if not: keep today's path (createSession with firstInput) and block uploads until the first send.

## CAS guard (TS-confirmed)
sendCommand enforces client-side: the 15 COMMANDS_REQUIRING_BASE_REVISION need baseRevision; the 6 ROW_TARGETING commands need baseLogEpoch (defaults to the subscribed session's epoch). Missing = ArgumentError, nothing sent. Callers must supply baseRevision from ConversationSnapshot.revision.
