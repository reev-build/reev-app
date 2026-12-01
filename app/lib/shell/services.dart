import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;

/// Picked-file registry. The composer port only passes (id, name); the app
/// registers bytes under the upload id at file-pick time and the WS upload
/// resolves them lazily (so sessionId is read when the upload starts, which
/// is what makes draft-session attachments work after prewarm).
class AttachmentRegistry {
  final _items = <String, _Pending>{};

  void register(String uploadId, Uint8List bytes,
          {required String? Function() sessionId,
          String mime = 'application/octet-stream'}) =>
      _items[uploadId] = _Pending(bytes, sessionId, mime);

  Future<PickedAttachment> resolve(String uploadId) async {
    final p = _items[uploadId];
    if (p == null) throw StateError('attachment $uploadId not registered');
    final sid = p.sessionId();
    if (sid == null) {
      // Draft with no session yet: caller must prewarm before uploading.
      throw StateError('attachment $uploadId has no session yet');
    }
    return PickedAttachment(p.bytes, sessionId: sid, mime: p.mime);
  }

  void forget(String uploadId) => _items.remove(uploadId);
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
    return await ref
        .read(composerCommandsProvider)
        .prewarmSession(workspaceId: wsId);
  } catch (_) {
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
    composerPortProvider.overrideWithValue(
        ReevWsComposerPort(cmds, workspaceIdForDraft: workspaceId)),
    composerCommandsProvider.overrideWithValue(cmds),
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

/// Placeholder `@` catalog: sessions of the active workspace. Plugins and
/// subagents come from host/mention-catalog/get once the hub client lands.
final sessionMentionCatalogProvider = Provider<MentionCatalog>((ref) {
  final base = ref.watch(activeComposerBaseProvider);
  if (base == null) return const MentionCatalog();
  final idx = ref.watch(sessionsIndexProvider(base.workspace));
  return MentionCatalog(sessions: [
    for (final s in idx.ordered)
      if ('${s['title'] ?? ''}'.isNotEmpty)
        MentionEntry('${s['sessionId']}', '${s['title']}'),
  ]);
});
