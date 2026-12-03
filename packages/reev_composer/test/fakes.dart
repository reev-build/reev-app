import 'dart:async';

import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

class FakeTransport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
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

ConversationSnapshot snapshotWith({bool canStop = false, String mode = 'startNow', List<String> queue = const []}) =>
    ConversationSnapshot(seq: 1, rest: {
      'control': {'canStop': canStop},
      'inputRouting': {'mode': mode},
    }, queueItems: [
      for (final q in queue) {'queueItemId': q}
    ]);
