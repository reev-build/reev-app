import 'dart:async';

import 'package:reev_state/reev_state.dart';

Row userRow(int id, {String? cmd, String origin = 'realUser'}) =>
    {'rowId': id, 'kind': 'userInput', 'origin': origin, 'sourceCommandId': cmd, 'turnId': 't1'};
Row asstRow(int id, String text) =>
    {'rowId': id, 'kind': 'assistantText', 'text': text, 'turnId': 't1'};
Row toolRow(int id) => {
      'rowId': id,
      'kind': 'toolCall',
      'inputText': '',
      'output': {'text': ''},
      'turnId': 't1'
    };

ConversationSnapshot snap(int seq, List<Row> rows,
        {int? first, List<Map<String, dynamic>> queue = const [], List<Map<String, dynamic>> pending = const []}) =>
    ConversationSnapshot(
        seq: seq,
        rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: first ?? (rows.isEmpty ? null : rowId(rows.first))),
        queueItems: queue,
        pendingCommands: pending);

class FakeTransport implements ConversationTransport {
  final List<Object> subscribeResults = []; // SubscribeAck or Object(error)
  int subscribeCalls = 0;
  final List<bool> forceSnapshotCalls = [];
  final List<String> unsubscribed = [];
  final List<int> recoverCalls = [];
  void Function(String, ConversationFrame)? onFrame;
  List<Row> rangeRows = [];
  Object? recoverError;

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq, bool forceSnapshot = false, required void Function(String, ConversationFrame) onFrame}) async {
    subscribeCalls++;
    forceSnapshotCalls.add(forceSnapshot);
    this.onFrame = onFrame;
    final r = subscribeResults.isEmpty ? SubscribeAck('sub$subscribeCalls') : subscribeResults.removeAt(0);
    if (r is SubscribeAck) return r;
    throw r;
  }

  @override
  Future<void> unsubscribe(String id) async => unsubscribed.add(id);
  @override
  Future<void> recover(String id, {required int fromSeq}) async {
    recoverCalls.add(fromSeq);
    if (recoverError != null) throw recoverError!;
  }

  @override
  Future<List<Row>> rowsRange(String sessionId, {required int beforeRowId, required int limit}) async =>
      rangeRows.where((r) => rowId(r) < beforeRowId).toList();
}

Future<void> pump() => Future<void>.delayed(Duration.zero);
