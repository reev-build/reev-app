// Bot-group rows: sender label, batch expansion, and the absent case.
//
// Every test here has a partner case: a row with no source must come out
// byte-identical to its input, because that is every row the app renders
// today, and the field is not written by the host yet.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

Map<String, dynamic> _source({
  String provider = 'feishu',
  String senderId = 'ou_9f2c1a',
  String senderName = 'Sara',
  List<Map<String, dynamic>> messages = const [],
}) =>
    {
      'kind': 'botGroup',
      'provider': provider,
      'botId': 'cli_a1',
      'chatId': 'oc_77',
      'threadId': 'omt_12',
      'senderId': senderId,
      'senderName': senderName,
      'messageId': 'om_root',
      'authorizationId': 'auth-1',
      'messages': messages,
    };

void main() {
  test('a row with no source is returned untouched', () {
    final row = <String, dynamic>{
      'rowId': 4,
      'kind': 'userInput',
      'origin': 'realUser',
      'text': 'hello',
    };
    final out = expandBotGroupRow(row);
    expect(out.length, 1);
    expect(identical(out.single, row), isTrue);
    expect(botGroupSourceOf(row['source']), isNull);
  });

  test('a genUi envelope under the same key is not a bot group source', () {
    final row = <String, dynamic>{
      'rowId': 5,
      'kind': 'userInput',
      'source': {'kind': 'genUi', 'path': '/page', 'provider': 'feishu'},
    };
    expect(botGroupSourceOf(row['source']), isNull);
    expect(expandBotGroupRow(row).length, 1);
  });

  test('a single-message source labels its sender and stays one row', () {
    final row = <String, dynamic>{
      'rowId': 6,
      'kind': 'userInput',
      'text': 'hi',
      'source': _source(),
    };
    final s = botGroupSourceOf(row['source'])!;
    expect(botGroupSenderLabel(s), 'Feishu · Sara');
    expect(s.isBatch, isFalse);
    expect(expandBotGroupRow(row).length, 1);
  });

  test('a batch expands to one row per message, each carrying its id', () {
    final row = <String, dynamic>{
      'rowId': 7,
      'kind': 'userInput',
      'text': 'batch',
      'source': _source(messages: [
        {'messageId': 'om_1', 'text': 'first', 'senderName': 'Sara', 'attachmentIndexes': [0]},
        {'messageId': 'om_2', 'text': 'second', 'senderName': 'Omar', 'attachmentIndexes': [1]},
      ]),
      'attachments': [
        {'fileName': 'a.png'},
        {'fileName': 'b.pdf'},
        {'fileName': 'shared.txt'},
      ],
    };
    final out = expandBotGroupRow(row);
    expect(out.length, 2);
    expect(out.map((r) => r['text']), ['first', 'second']);
    expect(out.map((r) => (r['source'] as Map)['messageId']), ['om_1', 'om_2']);
    expect(out.map((r) => botGroupSenderLabel(botGroupSourceOf(r['source'])!)),
        ['Feishu · Sara', 'Feishu · Omar']);
    // Every expanded row is marked as coming from a batch.
    expect(out.every((r) => r['botGroupBatch'] == true), isTrue);
    expect(out.every((r) => r['botGroupOriginRowId'] == 7), isTrue);
    // Attachments split by index; the unclaimed one rides the first row only.
    expect((out[0]['attachments'] as List).map((a) => (a as Map)['fileName']),
        ['a.png', 'shared.txt']);
    expect((out[1]['attachments'] as List).map((a) => (a as Map)['fileName']),
        ['b.pdf']);
  });

  test('an expanded row drops the batch list and the topic context', () {
    final row = <String, dynamic>{
      'rowId': 8,
      'kind': 'userInput',
      'source': {
        ..._source(messages: [
          {'messageId': 'om_1', 'text': 'a'},
          {'messageId': 'om_2', 'text': 'b'},
        ]),
        'topicContext': {'x': 1},
        'topicHistory': {'y': 2},
      },
    };
    final out = expandBotGroupRow(row);
    for (final r in out) {
      final s = r['source'] as Map;
      expect(s.containsKey('messages'), isFalse);
      expect(s.containsKey('topicContext'), isFalse);
      expect(s.containsKey('topicHistory'), isFalse);
      expect(s['kind'], 'botGroup');
      expect(s['chatId'], 'oc_77');
    }
  });

  test('a sender with no display name falls back to the id tail', () {
    final s = botGroupSourceOf(_source(provider: 'lark', senderId: 'ou_9f2c1a', senderName: ''))!;
    expect(botGroupSenderLabel(s), 'Lark · 9f2c1a');
  });

  test('a conversation expands with unique row ids', () {
    final rows = <Map<String, dynamic>>[
      {'rowId': 3, 'kind': 'userInput', 'text': 'plain'},
      {
        'rowId': 4,
        'kind': 'userInput',
        'text': 'batch',
        'source': _source(messages: [
          {'messageId': 'om_1', 'text': 'a'},
          {'messageId': 'om_2', 'text': 'b'},
        ]),
      },
      {'rowId': 5, 'kind': 'assistantText', 'text': 'reply'},
    ];
    final out = expandBotGroupRows(rows);
    expect(out.map((r) => r['rowId']), [3, 4, '4.1', 5]);
    expect(out.map((r) => r['text']), ['plain', 'a', 'b', 'reply']);
    // Only the batch's rows are marked; the others stay exactly as they were.
    expect(out.map((r) => isBotGroupBatchRow(r)), [false, true, true, false]);
    expect(out[1]['botGroupOriginRowId'], 4);
    expect(out[2]['botGroupOriginRowId'], 4);
  });
}
