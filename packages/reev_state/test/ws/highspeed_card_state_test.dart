import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

/// A fake service: the state layer's contract is what it does with the three calls, not
/// how they travel, so the tests drive the controller against recorded answers.
class FakeApi implements HighspeedCardApi {
  HighspeedSnapshot snapshotAnswer = const HighspeedSnapshot();
  HighspeedPrepareResult prepareAnswer =
      const HighspeedPrepareResult(kind: 'fallback');
  bool invalidateAnswer = true;

  final List<String> invalidated = [];
  final List<Map<String, Object?>> prepares = [];

  @override
  Future<HighspeedSnapshot> snapshot() async => snapshotAnswer;

  @override
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async {
    prepares.add({
      'taskId': taskId,
      'providerId': providerId,
      'model': model,
      'reasoningLevel': reasoningLevel,
      'waitBudgetMs': waitBudgetMs,
      'automationId': automationId,
    });
    return prepareAnswer;
  }

  @override
  Future<bool> invalidateCard(String cardId) async {
    invalidated.add(cardId);
    return invalidateAnswer;
  }

  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}

HighspeedCard _card({String id = 'c1', int expiresAt = 60000}) => HighspeedCard(
      cardId: id,
      taskId: 't1',
      provider: 'account:zai-highspeed-card',
      model: 'glm-x',
      issuedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      expiresAt: DateTime.fromMillisecondsSinceEpoch(expiresAt, isUtc: true),
    );

void main() {
  late FakeApi api;
  late DateTime now;

  HighspeedCardController controller() => HighspeedCardController(
        api: api,
        clock: () => now,
      );

  setUp(() {
    api = FakeApi();
    now = DateTime.fromMillisecondsSinceEpoch(30000, isUtc: true);
  });

  group('getSnapshot on load', () {
    test('a live card is active and counts down from its own expiry', () async {
      api.snapshotAnswer = HighspeedSnapshot(card: _card());
      final c = controller();

      await c.load();

      expect(c.phase, HighspeedCardPhase.active);
      expect(c.card?.model, 'glm-x');
      expect(c.remaining, const Duration(seconds: 30));
    });

    test('a draw in flight is drawing, not "no card"', () async {
      api.snapshotAnswer = const HighspeedSnapshot(drawing: true);
      final c = controller();

      await c.load();

      expect(c.phase, HighspeedCardPhase.drawing);
      expect(c.card, isNull);
    });

    test('nothing drawn is none', () async {
      final c = controller();
      await c.load();
      expect(c.phase, HighspeedCardPhase.none);
    });

    test('a card already past its expiry is expired, never shown', () async {
      api.snapshotAnswer = HighspeedSnapshot(card: _card(expiresAt: 1000));
      final c = controller();

      await c.load();

      expect(c.phase, HighspeedCardPhase.expired);
      expect(c.card, isNull);
      expect(c.expiredCardId, 'c1');
    });
  });

  group('prepareTurn on send', () {
    test('an accelerated answer adopts the card and hands back the execution',
        () async {
      api.prepareAnswer = HighspeedPrepareResult(
        kind: 'accelerated',
        card: _card(),
        execution: {
          'modelSelection': {
            'providerId': 'account:zai-highspeed-card',
            'modelId': 'glm-x',
            'options': {'reasoningLevel': 'high'}
          },
          'requestAuth': {
            'apiKey': 'sk-card',
            'headers': {'X-Highspeed-Card-ID': 'c1'}
          },
          'selectionFallback': {
            'providerId': 'account:zai-highspeed-card',
            'rules': [
              {'reason': 'highspeed_card_expired', 'providerErrorCode': '3402'}
            ],
            'target': {'providerId': 'orig', 'modelId': 'm0'},
          },
        },
      );
      final c = controller();

      final out = await c.prepareForSend(
        taskId: 't1',
        providerId: 'orig',
        model: 'm0',
        reasoningLevel: 'high',
      );

      expect(out.accelerated, isTrue);
      expect(c.phase, HighspeedCardPhase.active);
      expect(c.card?.cardId, 'c1');
      // The send budget is the one number, taken from the controller.
      expect(api.prepares.single['waitBudgetMs'], HighspeedCardController.sendWaitBudgetMs);
      expect(api.prepares.single['providerId'], 'orig');
      // Split the way the reference splits it: selection beside execution, credentials inside.
      final ex = out.execution!;
      expect((ex['modelSelection'] as Map)['providerId'], 'account:zai-highspeed-card');
      final me = ex['modelExecution'] as Map;
      expect(me['selectionScope'], 'execution');
      expect((me['requestAuth'] as Map)['headers']['X-Highspeed-Card-ID'], 'c1');
      expect((me['selectionFallback'] as Map)['rules'], isNotEmpty);
    });

    test('a fallback keeps its reason, adopts nothing and sends no execution',
        () async {
      api.prepareAnswer = const HighspeedPrepareResult(
          kind: 'fallback', reason: 'cooldown');
      final c = controller();

      final out = await c.prepareForSend(
          taskId: 't1', providerId: 'orig', model: 'm0');

      expect(out.accelerated, isFalse);
      expect(out.reason, 'cooldown');
      expect(out.execution, isNull);
      expect(c.phase, HighspeedCardPhase.none);
    });

    test('a throw clears the drawing state rather than leaving it stuck', () async {
      final c = controller();
      // No snapshot answer and a throwing api: use a controller whose api fails.
      final bad = _ThrowingApi();
      final cc = HighspeedCardController(api: bad, clock: () => now);
      await expectLater(
          cc.prepareForSend(taskId: 't1', providerId: 'orig', model: 'm0'),
          throwsA(isA<StateError>()));
      expect(cc.phase, HighspeedCardPhase.none);
      expect(c.phase, HighspeedCardPhase.none);
    });
  });

  group('invalidateCard on expiry', () {
    test('the tick that passes expiry drops the card and tells the host once',
        () async {
      api.snapshotAnswer = HighspeedSnapshot(card: _card(expiresAt: 40000));
      final c = controller();
      await c.load();
      expect(c.phase, HighspeedCardPhase.active);

      now = DateTime.fromMillisecondsSinceEpoch(40000, isUtc: true);
      await c.tick();

      expect(c.phase, HighspeedCardPhase.expired);
      expect(c.card, isNull);
      expect(api.invalidated, ['c1']);

      await c.tick();
      expect(api.invalidated, ['c1'], reason: 'expiry is told to the host once');
    });

    test('a tick before expiry leaves the card alone and calls nothing', () async {
      api.snapshotAnswer = HighspeedSnapshot(card: _card(expiresAt: 60000));
      final c = controller();
      await c.load();

      await c.tick();

      expect(c.phase, HighspeedCardPhase.active);
      expect(api.invalidated, isEmpty);
    });
  });
}

class _ThrowingApi implements HighspeedCardApi {
  @override
  Future<HighspeedSnapshot> snapshot() async => const HighspeedSnapshot();
  @override
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async =>
      throw StateError('service down');
  @override
  Future<bool> invalidateCard(String cardId) async => false;
  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}
