import 'package:flutter_riverpod/flutter_riverpod.dart' show Provider;
import 'package:material_ui/material_ui.dart' show ImageProvider;
import 'package:reev_state/reev_state.dart';

/// Result of a sendText: the outcome plus, for UI-owned slash commands, the
/// client action the hub intercepted (delta-39 clientAction contract).
class SendResult {
  const SendResult(this.outcome, {this.clientAction, this.sessionId});
  final SendOutcome outcome;

  /// UI-owned slash command intercepted hub-side before the engine (no turn
  /// started): {type: 'openReview'|'openModelPicker', sessionId, ...}.
  /// Unknown types must be ignored (additive contract).
  final Map<String, dynamic>? clientAction;

  /// Canonical session id reported by the ACK. When a send went to a
  /// prewarmed draft id the hub may promote it here; callers adopt it
  /// (draft -> real alias) so stop/mailbox/followup hit the real session.
  final String? sessionId;
}

/// How the server resolved a submitted input.
enum SendOutcome {
  /// ACK accepted (or duplicate): the input is owned by the server.
  accepted,

  /// Rejected by the authority (draft is restored).
  blocked,

  /// Held queue: user must choose clear/keep first (draft is restored).
  confirmationRequired,
}

/// `heldQueueDisposition` of the v4 sendText command.
enum HeldDisposition { clearQueueAndSend, keepQueueAndSend }

/// Where an input should go while the session is busy.
enum Delivery { startNow, queue, guide }

class SendTextRequest {
  const SendTextRequest({
    required this.commandId,
    required this.sessionId,
    required this.text,
    this.mention,
    this.modelSelection,
    this.modelExecution,
    this.mode,
    this.planEnabled,
    this.attachmentRefs = const [],
    this.delivery,
    this.heldDisposition,
    this.expectedHeldQueueItemIds,
  });
  final String commandId;
  final String? sessionId; // null = draft task (first send)
  final String text;
  final Map<String, dynamic>? mention;
  final Map<String, dynamic>? modelSelection;

  /// The execution the accelerated turn runs on: the card's credentials and the
  /// rules that let the same turn continue on the session's own selection when
  /// the card is refused (reference buildHighspeedRuntimeOverride,
  /// highspeedSend.ts:63-85 @ REEV archive 2026-12-01, copy c7735821). Null on
  /// an ordinary send.
  final Map<String, dynamic>? modelExecution;
  /// The submission's execution mode, frozen from the draft at submit
  /// (reference ComposerSubmissionConfig.mode). Plan travels as `build`.
  final String? mode;
  /// Plan as its own flag beside the mode (reference
  /// ComposerSubmissionConfig.planEnabled): the reference treats it
  /// orthogonally, and the host pins it before running the input.
  final bool? planEnabled;
  final List<String> attachmentRefs;
  final Delivery? delivery;
  final HeldDisposition? heldDisposition;
  final List<String>? expectedHeldQueueItemIds;
}

class FileHit {
  const FileHit(this.path, {this.isDirectory = false});
  final String path;
  final bool isDirectory;
  String get name => path.split('/').where((s) => s.isNotEmpty).lastOrNull ?? path;
}

/// What the composer needs from the app/transport. The real implementation
/// sits on the v4 command channel of reev_state's WS transport; tests use fakes.
abstract class ComposerPort {
  String newCommandId();

  /// Resolves once the authority ACKs. May throw on transport failure
  /// (the command is then still unsettled, see [ComposerFlow]).
  Future<SendResult> sendText(SendTextRequest r);

  Future<void> stop(String sessionId);

  Future<List<FileHit>> searchFiles(String workspacePath, String query);

  /// Starts (or retries) an upload and reports through
  /// [attachmentUploadsProvider]; returns the server ref when done.
  Future<String> uploadAttachment(String id, String name, void Function(double) onProgress);
}

/// Optional port capability: a local preview of a pending attachment.
///
/// The app holds the picked bytes, so the chip can show the picture before the
/// upload finishes (reference ConversationComposer.tsx:2406-2425 @82a618d4
/// renders the picked image itself in the chip). A port that holds no bytes
/// simply does not implement this, and the chip keeps its type icon.
abstract class ComposerAttachmentPreview {
  ImageProvider? attachmentPreview(String id);
}

final composerPortProvider = Provider<ComposerPort>(
    (ref) => throw UnimplementedError('override composerPortProvider'));
