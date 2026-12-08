import 'dart:async';
import 'dart:convert';

import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

/// The highspeed-card channel is served by `FnChannel`, so its parameters travel
/// as an argument array (`[obj]`, `[cardId]`, `[]`) and any other object is
/// refused with `proto.invalidPayload`. These tests pin the shape as well as the
/// parsing, because a bare object would work against nothing and fail in the hub.
class FakeChannel implements WsChannel {
  FakeChannel(this.onSend);
  final void Function(FakeChannel, Map<String, dynamic>) onSend;
  final _ctl = StreamController<String>();
  @override
  Stream<String> get messages => _ctl.stream;
  @override
  void send(String text) =>
      onSend(this, jsonDecode(text) as Map<String, dynamic>);
  void push(Object m) => _ctl.add(jsonEncode(m));
  @override
  Future<void> close() async => _ctl.close();
}

Map<String, Object?> _card({
  String id = 'c1',
  String model = 'glm-4.6',
  int issuedAt = 1000,
  int expiresAt = 61000,
}) =>
    {
      'cardId': id,
      'taskId': 'task-1',
      'provider': 'account:zai-highspeed-card',
      'model': model,
      'issuedAt': issuedAt,
      'expiresAt': expiresAt,
    };

void main() {
  late List<Map<String, dynamic>> sent;
  late Map<String, Object?> replies;
  late ReevWsClient client;
  late HighspeedCardApi api;

  setUp(() async {
    sent = [];
    replies = {};
    client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, hdr) async {
        final channel = FakeChannel((ch, m) {
          sent.add(m);
          switch (m['method']) {
            case 'v4/hello':
              ch.push({
                'id': m['id'],
                'result': {
                  'kind': 'hello',
                  'protocolVersion': 3,
                  'connectionId': 'c1',
                  'clientMode': 'web-remote-replayable',
                  'deliveryProfile': 'replayable',
                  'serverTime': 1,
                  'capabilities': {
                    'nativeDialogs': false,
                    'localTerminal': false,
                    'binaryFrames': false,
                    'compression': 'none'
                  },
                  'auth': {},
                }
              });
            case 'v4/initialize':
              ch.push({
                'id': m['id'],
                'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}
              });
            default:
              ch.push({'id': m['id'], 'result': replies[m['method']]});
          }
        });
        return channel;
      },
    );
    await client.ensureConnected();
    api = HighspeedCardApi(client);
    sent.clear();
  });

  tearDown(() async => client.dispose());

  group('getSnapshot', () {
    test(
        'sends no arguments and reads the card, the cooldown and the draw flag',
        () async {
      replies['host/highspeed-card/getSnapshot'] = {
        'card': _card(),
        'nextDrawAt': 121000,
        'drawing': true,
      };

      final s = await api.snapshot();

      expect(sent.single['method'], 'host/highspeed-card/getSnapshot');
      expect(sent.single['params'], isEmpty);
      expect(sent.single['params'], isA<List>());
      expect(s.card?.cardId, 'c1');
      expect(s.card?.model, 'glm-4.6');
      expect(s.card?.provider, 'account:zai-highspeed-card');
      expect(s.card?.expiresAt,
          DateTime.fromMillisecondsSinceEpoch(61000, isUtc: true));
      expect(s.nextDrawAt,
          DateTime.fromMillisecondsSinceEpoch(121000, isUtc: true));
      expect(s.drawing, isTrue);
    });

    test('no card is null, not an empty card', () async {
      replies['host/highspeed-card/getSnapshot'] = {
        'card': null,
        'nextDrawAt': null,
        'drawing': false,
      };

      final s = await api.snapshot();

      expect(s.card, isNull);
      expect(s.nextDrawAt, isNull);
      expect(s.drawing, isFalse);
    });

    test('a card without a model is refused rather than half-read', () async {
      final broken = _card()..remove('model');
      replies['host/highspeed-card/getSnapshot'] = {'card': broken};

      final s = await api.snapshot();

      expect(s.card, isNull);
    });
  });

  group('prepareTurn', () {
    test('sends the required selection as one object in an argument array',
        () async {
      replies['host/highspeed-card/prepareTurn'] = {
        'kind': 'accelerated',
        'card': _card(),
        'nextDrawAt': 61000,
      };

      await api.prepareTurn(
          taskId: 'task-1', providerId: 'zai', model: 'glm-4.6');

      expect(sent.single['method'], 'host/highspeed-card/prepareTurn');
      expect(sent.single['params'], [
        {'taskId': 'task-1', 'providerId': 'zai', 'model': 'glm-4.6'}
      ]);
    });

    test('the optional fields ride along only when they are given', () async {
      replies['host/highspeed-card/prepareTurn'] = {'kind': 'fallback'};

      await api.prepareTurn(
        taskId: 'task-1',
        providerId: 'zai',
        model: 'glm-4.6',
        reasoningLevel: 'high',
        waitBudgetMs: 800,
        automationId: 'auto-1',
      );

      expect((sent.single['params'] as List).single, {
        'taskId': 'task-1',
        'providerId': 'zai',
        'model': 'glm-4.6',
        'reasoningLevel': 'high',
        'waitBudgetMs': 800,
        'automationId': 'auto-1',
      });
    });

    test('an accelerated answer carries the card and the execution', () async {
      replies['host/highspeed-card/prepareTurn'] = {
        'kind': 'accelerated',
        'card': _card(),
        'nextDrawAt': 61000,
        'execution': {
          'baseUrl': 'https://example.test/api/v1/highspeed/',
          'model': 'glm-4.6'
        },
      };

      final r = await api.prepareTurn(
          taskId: 'task-1', providerId: 'zai', model: 'glm-4.6');

      expect(r.accelerated, isTrue);
      expect(r.reason, isNull);
      expect(r.card?.cardId, 'c1');
      expect(r.execution?['model'], 'glm-4.6');
    });

    test('a fallback names its reason and carries no card', () async {
      replies['host/highspeed-card/prepareTurn'] = {
        'kind': 'fallback',
        'reason': 'cooldown',
        'nextDrawAt': 999000,
      };

      final r = await api.prepareTurn(
          taskId: 'task-1', providerId: 'zai', model: 'glm-4.6');

      expect(r.accelerated, isFalse);
      expect(r.reason, 'cooldown');
      expect(r.card, isNull);
      expect(r.nextDrawAt,
          DateTime.fromMillisecondsSinceEpoch(999000, isUtc: true));
    });

    test('a foreign card is a fallback that still reports the card', () async {
      replies['host/highspeed-card/prepareTurn'] = {
        'kind': 'fallback',
        'reason': 'foreign-card',
        'card': _card(id: 'other', model: 'glm-5'),
      };

      final r = await api.prepareTurn(
          taskId: 'task-1', providerId: 'zai', model: 'glm-4.6');

      expect(r.reason, 'foreign-card');
      expect(r.card?.cardId, 'other');
    });
  });

  group('invalidateCard and healthy take the card id positionally', () {
    test('invalidateCard sends [cardId] and reads the boolean', () async {
      replies['host/highspeed-card/invalidateCard'] = true;

      expect(await api.invalidateCard('c1'), isTrue);
      expect(sent.single['params'], ['c1']);
    });

    test('a false answer means the host held a different card', () async {
      replies['host/highspeed-card/invalidateCard'] = false;

      expect(await api.invalidateCard('c1'), isFalse);
    });

    test('healthy parses the gateway token counts', () async {
      replies['host/highspeed-card/healthy'] = {
        'cardId': 'c1',
        'promptTokens': 12000,
        'completionTokens': 8000,
        'durationSeconds': 90,
      };

      final h = await api.healthy('c1');

      expect(sent.single['params'], ['c1']);
      expect(h?.cardId, 'c1');
      expect(h?.promptTokens, 12000);
      expect(h?.completionTokens, 8000);
      expect(h?.durationSeconds, 90);
    });

    test('a payload that is not a health answer is null', () async {
      replies['host/highspeed-card/healthy'] = {'ok': true};

      expect(await api.healthy('c1'), isNull);
    });
  });

  group('the card answers the toolbar\'s questions without a second call', () {
    final card = HighspeedCard.fromJson(_card(issuedAt: 0, expiresAt: 60000))!;

    test('remaining counts down and never goes negative', () {
      final now = DateTime.fromMillisecondsSinceEpoch(45000, isUtc: true);
      expect(card.remainingAt(now), const Duration(seconds: 15));

      final after = DateTime.fromMillisecondsSinceEpoch(90000, isUtc: true);
      expect(card.remainingAt(after), Duration.zero);
    });

    test('the card is expired at its own expiry instant, not after it', () {
      final at = DateTime.fromMillisecondsSinceEpoch(60000, isUtc: true);
      expect(card.isExpiredAt(at), isTrue);
      expect(card.isExpiredAt(at.subtract(const Duration(milliseconds: 1))),
          isFalse);
    });
  });
}
