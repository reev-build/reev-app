import 'package:flutter/foundation.dart' show debugPrint;
import 'package:reev_state/reev_state.dart';

import 'port.dart';

/// `ComposerPort` over reev_state's WS command channel. NOT compiled or tested here (no Flutter
/// SDK in the build environment); it is a thin mapping over `ReevComposerCommands`, which is
/// tested end to end against the Rust server. Compile it in the composer package and add the
/// provider override: `composerPortProvider.overrideWithValue(ReevWsComposerPort(cmds, workspaceIdForDraft: () => workspaceId))`.
class ReevWsComposerPort implements ComposerPort {
  ReevWsComposerPort(this.cmds, {this.workspaceIdForDraft});
  final ReevComposerCommands cmds;

  /// Workspace id (createSession `workspaceId`, not a path) for a draft task's first send (`SendTextRequest` carries no workspace id).
  final String? Function()? workspaceIdForDraft;

  @override
  String newCommandId() => cmds.newId();

  @override
  Future<SendResult> sendText(SendTextRequest r) async {
    final o = await cmds.sendText(
      commandId: r.commandId,
      sessionId: r.sessionId,
      text: r.text,
      workspaceId: r.sessionId == null ? workspaceIdForDraft?.call() : null,
      modelSelection: r.modelSelection,
      modelExecution: r.modelExecution,
      mode: r.mode,
      planEnabled: r.planEnabled,
      attachmentRefs: r.attachmentRefs,
      delivery: r.delivery?.name,
      heldQueueDisposition: r.heldDisposition?.name,
      expectedHeldQueueItemIds: r.expectedHeldQueueItemIds,
    );
    return SendResult(switch (o.outcome) {
      WireSendOutcome.accepted => SendOutcome.accepted,
      WireSendOutcome.blocked => SendOutcome.blocked,
      WireSendOutcome.confirmationRequired => SendOutcome.confirmationRequired,
    }, clientAction: o.clientAction, sessionId: o.sessionId);
  }

  @override
  Future<void> stop(String sessionId) async {
    // Stop-path trace for the emulator finding (button tapped, run kept
    // spinning): log send + outcome so logcat shows whether the interrupt
    // left the app and how the hub answered.
    debugPrint('[reev.composer] stop -> $sessionId');
    try {
      await cmds.stop(sessionId);
      debugPrint('[reev.composer] stop acked $sessionId');
    } catch (e) {
      debugPrint('[reev.composer] stop FAILED $sessionId: $e');
      rethrow;
    }
  }

  @override
  Future<List<FileHit>> searchFiles(String workspacePath, String query) async => [
        for (final h in await cmds.searchFiles(workspacePath, query)) FileHit(h.path, isDirectory: h.isDirectory)
      ];

  @override
  Future<String> uploadAttachment(String id, String name, void Function(double) onProgress) =>
      cmds.uploadAttachment(id, name, onProgress);
}
