import 'dart:async';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' show ImageProvider, MemoryImage;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';
import '../screens/active_composer_base.dart';
import 'host_services.dart';
import 'mention_hub.dart';
import 'network_state.dart';
import 'whiteboard_store.dart';

/// Picked-file registry. The composer port only passes (id, name); the app
/// registers bytes under the upload id at file-pick time and the WS upload
/// resolves them lazily (so sessionId is read when the upload starts, which
/// is what makes draft-session attachments work after prewarm).
class AttachmentRegistry {
  final _items = <String, _Pending>{};
  final _tooLarge = <String>{};

  void register(String uploadId, Uint8List bytes,
          {required String? Function() sessionId,
          String mime = 'application/octet-stream'}) =>
      _items[uploadId] = _Pending(bytes, sessionId, mime);

  Future<PickedAttachment> resolve(String uploadId) async {
    if (_tooLarge.contains(uploadId)) {
      throw const TransportError(
          TransportErrorKind.other, 'fault.attachment.tooLarge');
    }
    final p = _items[uploadId];
    if (p == null) throw StateError('attachment $uploadId not registered');
    final sid = p.sessionId();
    if (sid == null) {
      // Draft with no session yet: caller must prewarm before uploading.
      throw StateError('attachment $uploadId has no session yet');
    }
    return PickedAttachment(p.bytes, sessionId: sid, mime: p.mime);
  }

  /// A pick over the upload limit: no bytes are held; the upload fails with
  /// the typed too-large fault so the composer can show the honest text.
  void markTooLarge(String uploadId) => _tooLarge.add(uploadId);

  void forget(String uploadId) {
    _items.remove(uploadId);
    _tooLarge.remove(uploadId);
  }

  /// The picked bytes, for the composer chip's thumbnail while the upload is
  /// still in flight. Null once forgotten, or when the pick was rejected
  /// unread for size.
  Uint8List? bytesFor(String uploadId) => _items[uploadId]?.bytes;
}

/// Adds the pending-attachment thumbnail to the composed port: the registry
/// holds the picked bytes, so an attached photo shows as the picture instead
/// of a generic file icon (reference ConversationComposer.tsx:2406-2425).
class PreviewingComposerPort
    implements ComposerPort, ComposerAttachmentPreview {
  PreviewingComposerPort(this._inner, this._registry);
  final ComposerPort _inner;
  final AttachmentRegistry _registry;

  @override
  ImageProvider? attachmentPreview(String id) {
    final bytes = _registry.bytesFor(id);
    return bytes == null ? null : MemoryImage(bytes);
  }

  @override
  String newCommandId() => _inner.newCommandId();
  @override
  Future<SendResult> sendText(SendTextRequest r) => _inner.sendText(r);
  @override
  Future<void> stop(String sessionId) => _inner.stop(sessionId);
  @override
  Future<List<FileHit>> searchFiles(String workspacePath, String query) =>
      _inner.searchFiles(workspacePath, query);
  @override
  Future<String> uploadAttachment(
          String id, String name, void Function(double) onProgress) =>
      _inner.uploadAttachment(id, name, onProgress);
}

class _Pending {
  _Pending(this.bytes, this.sessionId, this.mime);
  final Uint8List bytes;
  final String? Function() sessionId;
  final String mime;
}

final attachmentRegistryProvider =
    Provider<AttachmentRegistry>((_) => AttachmentRegistry());

/// Active workspace identity for draft tasks (createSession workspaceId, not
/// a path).
/// Workspaces and projects reported by the hub (reev/workspace/list,
/// reev/project/list). The sidebar groups tasks by project from these.
final workspaceEntriesProvider = StateProvider<List<WorkspaceEntry>>((_) => const []);
final projectEntriesProvider = StateProvider<List<ProjectEntry>>((_) => const []);

final activeWorkspaceIdProvider = StateProvider<String?>((_) => null);

/// Draft-session prewarm (original: a draft task gets a real session id when
/// it opens, so attachment uploads can start before the first send). Resolves
/// once per active workspace with the admitted draft session id; null while
/// offline or rejected, in which case the composer stays in draft mode. The
/// home composer is re-keyed with the id, so its first send is a normal
/// sendText on the prewarmed session.
final draftSessionProvider = FutureProvider<String?>((ref) async {
  final wsId = ref.watch(activeWorkspaceIdProvider);
  if (wsId == null) return null;
  try {
    final sid = await ref
        .read(composerCommandsProvider)
        .prewarmSession(workspaceId: wsId);
    return sid;
  } catch (e) {
    return null;
  }
});

/// Workspace-hook review gate (user ruling 7:34: hooks execute normally,
/// tied to the access mode - NO review/approval gate by default). True
/// re-enables the dormant v35 pending-review banner.
final hookReviewGateProvider = StateProvider<bool>((_) => false);

/// Live zcode-session service client (hub overlay6/7): turn entry via
/// sendMessage, control commands, and the typed push stream (live tokens,
/// permission/userInput requests). Null until a connection exists.
final zcodeSessionApiProvider = Provider<ZcodeSessionApi?>((_) => null);

/// Live highspeed-card service client (`host/highspeed-card/*`). Null until a
/// connection exists, the same as the session client above, so demo mode draws
/// no card.
final highspeedCardApiProvider = Provider<HighspeedCardApi?>((_) => null);

/// The session's one highspeed controller, created on first read and kept for
/// as long as the composer watches it. Nothing in the app used to create one,
/// which is why the card could never appear even when the host held it.
///
/// `load()` runs once here, on open and before a send is possible, and is never
/// re-issued: it adopts the snapshot's card unconditionally, so an answer that
/// landed after a send had adopted a fresher card would clobber it with the
/// older one. The empty key is the home composer, which has no session yet.
final highspeedCardControllerProvider = Provider.autoDispose
    .family<HighspeedCardController?, String>((ref, sessionId) {
  final api = ref.watch(highspeedCardApiProvider);
  if (api == null) return null;
  final controller = HighspeedCardController(api: api);
  unawaited(controller.load());
  return controller;
});

/// Bumped when the hub's file-watcher reports changes under the active
/// workspace; the explorer tree and the git pane refresh on it.
final workspaceFsTickProvider = StateProvider<int>((_) => 0);

/// Build the provider overrides that connect composer + conversation state to
/// a live WS transport. Pass the already-created transport (the dart:io
/// connector from reev_state/reev_ws_io.dart lives in main.dart so tests stay
/// Flutter/web-safe).
List<Override> reevTransportOverrides({
  required ReevWsConversationTransport transport,
  required AttachmentRegistry attachments,
  required String? Function() workspaceId,
  String? Function(String sessionId)? foregroundExecutionId,
  ModelCatalog? catalog,
}) {
  final cmds = ReevComposerCommands(transport,
      attachments: attachments.resolve,
      foregroundExecutionId: foregroundExecutionId);
  return [
    conversationTransportProvider.overrideWithValue(transport),
    // File search rides the hub `file` channel (A2); everything else stays
    // on the WS command channel.
    composerPortProvider.overrideWith((ref) => PreviewingComposerPort(
        HubSearchComposerPort(
            ReevWsComposerPort(cmds, workspaceIdForDraft: workspaceId),
            () => ref.read(hostRpcProvider),
            () => ref.read(activeComposerBaseProvider)?.workspace.identity),
        attachments)),
    composerCommandsProvider.overrideWithValue(cmds),
    // Offline gate: the composer refuses a send while the phone has no network
    // instead of letting the local hub start a turn that can only die at the
    // provider call. Reads the app's one connectivity source.
    composerNetworkGateProvider.overrideWith((ref) =>
        ComposerNetworkGate(offline: ref.watch(networkStateProvider).isOffline)),
    attachmentRegistryProvider.overrideWithValue(attachments),
    if (catalog != null) modelCatalogProvider.overrideWithValue(catalog),
  ];
}

/// Draft-session prewarm. Call once when a draft task opens (persist the
/// returned id with the draft, subscribe, use it for attachment uploads, then
/// send the first message as a normal sendText on it). Retry after reconnect
/// with the same ids.
final composerCommandsProvider = Provider<ReevComposerCommands>(
    (_) => throw UnimplementedError('override composerCommandsProvider'));

Future<String> prewarmDraftSession(WidgetRef ref, String workspaceId,
        {String? sessionId, String? commandId}) =>
    ref.read(composerCommandsProvider).prewarmSession(
        workspaceId: workspaceId, sessionId: sessionId, commandId: commandId);

/// `@` catalog: hub-backed sessions/plugins/subagents (see mention_hub.dart,
/// A1/B1/B3), plus the device-local whiteboards. Boards have no hub on
/// purpose (mention_hub.dart:37, whiteboard_store.dart), so they are read
/// from the workspace's local store and offered beside the sessions, which is
/// what the reference's mention panel does with them
/// (packages/ui/src/mentions/providers/whiteboardMentionProvider.ts:7-50
/// @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)). Kept under the
/// historical name for the bootstrap override.
final sessionMentionCatalogProvider = Provider<MentionCatalog>((ref) {
  final hub = ref.watch(hubMentionCatalogProvider);
  final base = ref.watch(activeComposerBaseProvider);
  final boards = base == null
      ? const <WhiteboardBoard>[]
      : ref.watch(
          whiteboardBoardsProvider(whiteboardWorkspaceKey(base.workspace)));
  if (boards.isEmpty) return hub;
  return MentionCatalog(
    plugins: hub.plugins,
    sessions: hub.sessions,
    subagents: hub.subagents,
    boards: [for (final b in boards) MentionEntry(b.id, b.name)],
  );
});
