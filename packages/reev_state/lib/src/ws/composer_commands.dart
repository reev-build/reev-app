import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart' show sha256;

import '../core/errors.dart';
import 'reev_ws_client.dart' show newCommandId;
import 'ws_conversation_transport.dart';

/// Outcome of a sendText, same three cases as `reev_composer`'s `SendOutcome`.
enum WireSendOutcome { accepted, blocked, confirmationRequired }

/// sendText ACK outcome plus the delta-39 clientAction payload when the hub
/// intercepted a UI-owned slash command (no turn started).
class WireSendResult {
  const WireSendResult(this.outcome, {this.clientAction, this.sessionId});
  final WireSendOutcome outcome;

  /// The ACK's action object verbatim ({type, sessionId, focus?, ...}).
  final Map<String, dynamic>? clientAction;

  /// The session id the ACK reports. On a sendText to a prewarmed draft id
  /// the hub may promote the draft to its canonical id here; callers must
  /// adopt it (draft -> real alias) or later stop/mailbox commands keep
  /// hitting the unknown draft id (emulator a4238f1).
  final String? sessionId;
}

/// Delta-39: extract a clientAction from a sendText ACK result payload, or
/// null when the ACK is an ordinary accepted/blocked ack.
Map<String, dynamic>? wireClientAction(Object? ackResult) {
  if (ackResult is Map &&
      ackResult['type'] == 'clientAction' &&
      ackResult['action'] is Map) {
    return (ackResult['action'] as Map).cast<String, dynamic>();
  }
  return null;
}

class WireFileHit {
  const WireFileHit(this.path, this.isDirectory);
  final String path;
  final bool isDirectory;
}

/// A picked file as the app knows it. The composer port passes only `id` and `name`; the app
/// registers the bytes, MIME type and owning session under the upload id.
class PickedAttachment {
  const PickedAttachment(this.bytes, {required this.sessionId, this.mime = 'application/octet-stream'});
  final Uint8List bytes;
  final String sessionId;
  final String mime;
}

typedef AttachmentSource = Future<PickedAttachment> Function(String uploadId);

const attachmentChunkMaxBytes = 512 * 1024;
const attachmentMaxBytes = 20 * 1024 * 1024;

/// How many files one composer may hold. Reference `MAX_CHAT_ATTACHMENTS`
/// (packages/ui/src/lib/chatAttachments.ts:40 @82a618d4); a pick that would go
/// over is cut and the composer says so (useComposerAttachments.ts:717-725).
const attachmentMaxCount = 10;
const attachmentUploadMaxChunks = 64;
const attachmentUploadMaxConcurrent = 16;

/// ACK `reasonCode` values meaning "ask the user about the held queue again": no disposition
/// given in `choice` routing, or the queue changed after the dialog opened (TS gateway codes).
const heldQueueReasonCodes = {'heldQueueDispositionRequired', 'guard.heldQueueConfirmationStale'};

/// Flutter-free command channel behind `ComposerPort`. Shapes follow the TS v4 gateway ground
/// truth, except [searchFiles]'s method name, which is a provisional REEV RPC.
class ReevComposerCommands {
  ReevComposerCommands(this.transport,
      {required this.attachments,
      this.foregroundExecutionId,
      this.inputOrigin = 'mobile',
      this.searchMethod = 'reev/workspace/searchFiles'});
  final ReevWsConversationTransport transport;
  final AttachmentSource attachments;

  /// `control.activeWorks` foreground execution for `stop.expectedForegroundExecutionId`.
  final String? Function(String sessionId)? foregroundExecutionId;
  final String inputOrigin;
  final String searchMethod;
  int _activeUploads = 0;
  final Map<String, Map<String, dynamic>> _refs = {}; // ref -> AttachmentRef

  String newId() => newCommandId();

  /// `sessionId == null` is a draft task's first send: a `createSession` command (the
  /// envelope allows a null session only for it). `@` mentions live inside [text].
  Future<WireSendResult> sendText({
    required String commandId,
    required String? sessionId,
    required String text,
    String? workspaceId,
    Map<String, dynamic>? modelSelection,
    /// The accelerated turn's execution (card credentials plus the fallback
    /// rules). It rides beside [modelSelection], never instead of it.
    Map<String, dynamic>? modelExecution,
    /// Submission mode, frozen from the composer's draft at submit. The host
    /// pins it on the session before running the input (engine_executor.rs
    /// apply_submission_state), which is the only way a mode picked before the
    /// session could commit a switch reaches the turn.
    String? mode,
    /// Plan beside the mode: the reference sends it as its own flag and the
    /// host applies it with setPlanEnabled before the input.
    bool? planEnabled,
    List<String> attachmentRefs = const [],
    String? delivery, // startNow | queue | guide
    String? heldQueueDisposition,
    List<String>? expectedHeldQueueItemIds,
    /// v4 sendText origin tag (top-level payload key next to `text`):
    /// {"kind":"genUi","path":...,"title"?} or {"kind":"pluginUi","pluginId":...,"toolCallId":...}.
    Map<String, dynamic>? source,
    Map<String, dynamic> extraPayload = const {},
  }) async {
    final atts = [
      for (final r in attachmentRefs)
        _refs[r] ?? (throw ArgumentError('unknown attachment ref $r: not uploaded by this client'))
    ];
    final payload = <String, dynamic>{};
    if (sessionId == null) {
      if (workspaceId == null) throw ArgumentError('createSession needs workspaceId');
      payload['workspaceId'] = workspaceId;
      payload['firstInput'] = {
        'text': text,
        if (atts.isNotEmpty) 'attachments': atts,
        if (modelSelection != null) 'modelSelection': modelSelection,
        if (modelExecution != null) 'modelExecution': modelExecution,
        if (mode != null) 'mode': mode,
        if (planEnabled != null) 'planEnabled': planEnabled,
      };
    } else {
      payload.addAll({
        'text': text,
        if (atts.isNotEmpty) 'attachments': atts,
        if (delivery != null) 'requestedDelivery': delivery,
        if (modelSelection != null) 'modelSelection': modelSelection,
        if (modelExecution != null) 'modelExecution': modelExecution,
        if (mode != null) 'mode': mode,
        if (planEnabled != null) 'planEnabled': planEnabled,
        if (heldQueueDisposition != null) 'heldQueueDisposition': heldQueueDisposition,
        if (expectedHeldQueueItemIds != null) 'expectedHeldQueueItemIds': expectedHeldQueueItemIds,
        'inputOrigin': inputOrigin,
        if (source != null) 'source': source,
      });
    }
    payload.addAll(extraPayload);
    try {
      final ack = await transport.sendCommand(
        type: sessionId == null ? 'createSession' : 'sendText',
        sessionId: sessionId,
        payload: payload,
        commandId: commandId,
      );
      if (ack.isAdmitted) {
        // Delta-39: UI-owned slash commands are intercepted hub-side; the ACK
        // carries {type:'clientAction', action:{...}} and no turn starts.
        final ca = wireClientAction(ack.result);
        final r = ack.result;
        final sid = r is Map && r['sessionId'] is String && (r['sessionId'] as String).isNotEmpty
            ? r['sessionId'] as String
            : null;
        return WireSendResult(WireSendOutcome.accepted, clientAction: ca, sessionId: sid);
      }
      if (heldQueueReasonCodes.contains(ack.reasonCode)) {
        return const WireSendResult(WireSendOutcome.confirmationRequired);
      }
      // Emulator triage (2026-12-02): the composer shows only the generic
      // blocked string; log the definitive reason so logcat carries it.
      // NOT assert-gated: release builds strip asserts, which hid this line
      // in every non-debug build (why merged-38/40/41 logcats were silent).
      // ignore: avoid_print
      print('reev.send blocked: status=${ack.status} reasonCode=${ack.reasonCode} type=${sessionId == null ? 'createSession' : 'sendText'}');
      return const WireSendResult(WireSendOutcome.blocked); // rejected / stale / failed / noop: definitive, not sent
    } on TransportError catch (e) {
      // Envelope faults come back as RPC errors: definitive. Socket loss (recycle) rethrows:
      // the caller must not replay.
      if (e.kind == TransportErrorKind.other &&
          (e.message.startsWith('proto.') || e.message.startsWith('fault.command'))) {
        return const WireSendResult(WireSendOutcome.blocked);
      }
      rethrow;
    }
  }

  /// Draft-session prewarm: a `createSession` command with NO `firstInput`, so the draft task
  /// gets a real session id before the first send (attachment uploads need one). The client
  /// picks the id (`payload.sessionId`, optional in the TS createSession schema) so no ACK field
  /// is needed. Envelope `sessionId` is null. Returns the session id; subscribe to it and send the
  /// first message as a normal `sendText` on it. Never replayed: on a lost connection the caller
  /// may retry with the SAME [sessionId] and [commandId] (duplicate ACK is admitted).
  Future<String> prewarmSession({required String workspaceId, String? sessionId, String? commandId}) async {
    final sid = sessionId ?? newSessionId();
    final ack = await transport.sendCommand(
        type: 'createSession',
        sessionId: null,
        commandId: commandId,
        payload: {'workspaceId': workspaceId, 'sessionId': sid});
    if (!ack.isAdmitted) {
      throw TransportError(TransportErrorKind.other, 'createSession ${ack.status} ${ack.reasonCode ?? ''}');
    }
    // The hub's ACK result may carry the canonical sessionId; adopt it when
    // present (merged-40 hubs echo the client-picked id, older ones assign).
    final r = ack.result;
    if (r is Map && r['sessionId'] is String && (r['sessionId'] as String).isNotEmpty) {
      return r['sessionId'] as String;
    }
    return sid;
  }

  String newSessionId() => 'draft-${newCommandId()}';

  Future<void> stop(String sessionId) async {
    final exec = foregroundExecutionId?.call(sessionId);
    final ack = await transport.sendCommand(
        type: 'stop',
        sessionId: sessionId,
        payload: {if (exec != null) 'expectedForegroundExecutionId': exec});
    if (!ack.isAdmitted && ack.status != 'noop') {
      throw TransportError(TransportErrorKind.other, 'stop ${ack.status} ${ack.reasonCode ?? ''}');
    }
  }

  /// `@` suggestions for one workspace root (fileService.searchWorkspaceFiles semantics):
  /// result `{entries:[{name,path,relativePath,type}]}`; returns `relativePath` as the mention path, retries once with `refresh: true` on empty.
  Future<List<WireFileHit>> searchFiles(String rootPath, String query, {int limit = 1000}) async {
    Future<List<WireFileHit>> run(bool refresh) async {
      final res = await transport.call(searchMethod,
          {'rootPath': rootPath, 'query': query, 'limit': limit, if (refresh) 'refresh': true});
      final list = (res is Map ? (res['entries'] ?? const []) as List : const <dynamic>[]);
      final seen = <String>{};
      return [
        for (final h in list.cast<Map>())
          if (seen.add(h['path'] as String))
            WireFileHit('${h['relativePath'] ?? h['path']}', h['type'] == 'directory')
      ];
    }

    final first = await run(false);
    return first.isNotEmpty ? first : run(true);
  }

  /// Chunked, resumable-on-begin upload: begin, base64 chunks (<=512 KiB raw, <=64, <=20 MiB),
  /// commit -> ref. Progress is chunks acknowledged. Failure aborts and throws; the composer's
  /// retry starts a fresh upload (new uploadId).
  Future<String> uploadAttachment(String id, String name, void Function(double) onProgress) async {
    if (_activeUploads >= attachmentUploadMaxConcurrent) {
      throw const TransportError(TransportErrorKind.other, 'fault.attachment.concurrentLimit');
    }
    _activeUploads++;
    final uploadId = 'up-${newCommandId()}';
    var sessionId = '';
    var begun = false;
    try {
      final f = await attachments(id);
      sessionId = f.sessionId;
      final bytes = f.bytes;
      if (bytes.length > attachmentMaxBytes) {
        throw const TransportError(TransportErrorKind.other, 'fault.attachment.tooLarge');
      }
      final n = (bytes.length + attachmentChunkMaxBytes - 1) ~/ attachmentChunkMaxBytes;
      onProgress(0);
      final b = await transport.call('v4/attachment/begin', {
        'uploadId': uploadId,
        'sessionId': sessionId,
        'fileName': name,
        'mime': f.mime,
        'totalBytes': bytes.length,
        'totalChunks': n,
        'checksum': 'sha256:${sha256.convert(bytes)}',
      }) as Map;
      begun = true;
      var next = (b['nextChunkIndex'] as int?) ?? 0;
      String? ref = b['state'] == 'committed' ? b['ref'] as String? : null;
      if (ref == null) {
        while (next < n) {
          final s = next * attachmentChunkMaxBytes;
          final e = (s + attachmentChunkMaxBytes).clamp(0, bytes.length);
          final r = await transport.call('v4/attachment/chunk', {
            'uploadId': uploadId,
            'sessionId': sessionId,
            'chunkIndex': next,
            'dataBase64': base64Encode(bytes.sublist(s, e)),
          }) as Map;
          next = (r['nextChunkIndex'] as int?) ?? next + 1;
          onProgress(n == 0 ? 1 : next / n);
        }
        final c = await transport.call('v4/attachment/commit',
            {'uploadId': uploadId, 'sessionId': sessionId}) as Map;
        ref = c['ref'] as String;
      }
      onProgress(1);
      _refs[ref] = {'ref': ref, 'fileName': name, 'mime': f.mime, 'bytes': bytes.length};
      return ref;
    } catch (_) {
      if (begun) {
        unawaited(transport
            .call('v4/attachment/abort', {'uploadId': uploadId, 'sessionId': sessionId})
            .then((_) {}, onError: (_) {}));
      }
      rethrow;
    } finally {
      _activeUploads--;
    }
  }
}
