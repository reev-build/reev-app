import 'dart:async';

import 'package:material_ui/material_ui.dart' show ImageProvider;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

class FakeTransport implements ConversationTransport, CommandTransport {
  void Function(String, ConversationFrame)? onFrame;

  /// Commands this fake was asked to send, in order.
  final commands = <String>[];

  /// Acks to hand back, in order. Empty means "accepted". A test that needs a
  /// rejection pushes one here instead of loosening the composer.
  final commandAcks = <CommandAckResult>[];
  int? lastBaseRevision;
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq, bool forceSnapshot = false, required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame = onFrame;
    return const SubscribeAck('sub1');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId, {required int beforeRowId, required int limit}) async => [];

  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
  }) async {
    commands.add(type);
    lastBaseRevision = baseRevision;
    if (commandAcks.isEmpty) {
      return CommandAckResult(commandId ?? 'cmd', 'accepted', 0);
    }
    return commandAcks.removeAt(0);
  }
}

class FakePort implements ComposerPort {
  final sent = <SendTextRequest>[];
  final stops = <String>[];
  Completer<SendResult>? gate;
  SendResult result = const SendResult(SendOutcome.accepted);
  Object? sendError;
  int ids = 0;
  List<FileHit> files = const [];
  final searches = <String>[];
  Map<String, Completer<List<FileHit>>> searchGates = {};
  @override
  String newCommandId() => 'cmd-${++ids}';
  @override
  Future<SendResult> sendText(SendTextRequest r) async {
    sent.add(r);
    if (gate != null) return gate!.future;
    if (sendError != null) throw sendError!;
    return result;
  }

  @override
  Future<void> stop(String sessionId) async => stops.add(sessionId);
  @override
  Future<List<FileHit>> searchFiles(String workspacePath, String query) {
    searches.add(query);
    final g = searchGates[query];
    return g != null ? g.future : Future.value(files);
  }

  @override
  Future<String> uploadAttachment(String id, String name, void Function(double) onProgress) async {
    onProgress(.5);
    if (name.startsWith('bad')) throw StateError('x');
    if (name.startsWith('huge')) {
      throw const TransportError(TransportErrorKind.other, 'fault.attachment.tooLarge');
    }
    return 'ref-$id';
  }
}

Future<void> pump() => Future<void>.delayed(Duration.zero);

/// The session's saved model, in the snapshot shape the composer reads
/// (`settings.model.current.ref`).
Map<String, dynamic> sessionSettings(String providerId, String modelId) => {
      'model': {
        'current': {
          'ref': {'providerId': providerId, 'modelId': modelId},
        },
      },
    };

ConversationSnapshot snapshotWith(
    {bool canStop = false,
    String mode = 'startNow',
    List<String> queue = const [],
    int? revision,
    Map<String, dynamic>? settings}) {
  final rest = <String, dynamic>{
    'control': {'canStop': canStop},
    'inputRouting': {'mode': mode},
  };
  // The CAS revision a command is sent at: null means the composer has nothing
  // to commit against and never sends.
  if (revision != null) rest['revision'] = revision;
  if (settings != null) rest['settings'] = settings;
  return ConversationSnapshot(seq: 1, rest: rest, queueItems: [
    for (final q in queue) {'queueItemId': q}
  ]);
}

/// A port that also supplies a local preview for a pending attachment
/// ([ComposerAttachmentPreview]): the app's registry holds the picked bytes, so
/// the chip can show the picture before the upload finishes.
class PreviewPort extends FakePort implements ComposerAttachmentPreview {
  ImageProvider? preview;
  @override
  ImageProvider? attachmentPreview(String id) => preview;
}
