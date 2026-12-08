import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

/// Rows 28/29: the toolbar's highspeed card surface.
///
/// Every case here is stated as what the toolbar shows for a given card state,
/// because that is the whole contract: the indicator, the countdown and the lock
/// are drawings of [HighspeedCardController], not a second opinion about whether
/// the turn is accelerated.

const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');
const key = ComposerKey(ws, scope, 's1');

const catalog = ModelCatalog(
  [ProviderOption('zai', 'Z.ai')],
  [ModelOption('zai', 'glm', 'GLM-4.6')],
);

const indicatorKey = ValueKey('composer.highspeed.indicator');
const countdownKey = ValueKey('composer.highspeed.countdown');

ComposerLabels _labels() => ComposerLabels(
  hint: 'Message REEV',
  send: 'Send',
  stop: 'Stop',
  attach: 'Attach',
  remove: (n) => 'Remove $n',
  failed: (n) => '$n, failed',
  model: 'Model',
  provider: 'Provider',
  thought: 'Thinking',
  heldTitle: 'Queued messages are paused',
  heldClear: 'Clear queue and send',
  heldKeep: 'Keep queue and send',
  heldCancel: 'Cancel',
  heldDescription: (n) => 'Clear the $n queued messages?',
  retry: 'Retry',
  reconnect: 'Reconnect',
  dismissError: 'Dismiss error',
  sendFailed: 'Could not send. Your text is restored.',
  blocked: 'Not allowed right now.',
  chooseThought: 'Choose a thinking level',
  chooseLevel: 'Choose level',
  connectionLost: 'Connection lost. Reconnecting…',
  noWorkspace: 'No folder selected for this chat.',
  titles: SuggestionTitles(
    commands: 'Commands',
    agents: 'Agents',
    skills: 'Skills',
    plugins: 'Plugins',
    files: 'Files',
    sessions: 'Sessions',
  ),
  contextTitle: 'Context windows',
  contextDescription:
      'Prompt text, tool calls, and responses share this window.',
  contextUsage: (u, n) => 'Context usage $u of $n',
  highspeedLabel: 'Highspeed',
  highspeedModelLocked: 'Model locked while Highspeed is active',
  highspeedOriginalModel: (m) => 'Original model: $m',
  highspeedExpiresAt: (t) => 'Expires at $t',
  highspeedRemainingTime: (t) => 'Time remaining $t',
);

/// A fake service: what the surface may draw is decided by the controller's
/// answers, so the tests hand the controller those answers directly.
class _Api implements HighspeedCardApi {
  _Api({this.card, this.drawing = false});

  HighspeedCard? card;
  bool drawing;
  final invalidated = <String>[];

  @override
  Future<HighspeedSnapshot> snapshot() async =>
      HighspeedSnapshot(card: card, drawing: drawing);

  @override
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async => const HighspeedPrepareResult(kind: 'fallback');

  @override
  Future<bool> invalidateCard(String cardId) async {
    invalidated.add(cardId);
    return true;
  }

  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}

HighspeedCard _card({
  String model = 'GLM-4.6-HS',
  required DateTime expiresAt,
}) => HighspeedCard(
  cardId: 'card-1',
  taskId: 's1',
  provider: 'account:zai-highspeed-card',
  model: model,
  issuedAt: expiresAt.subtract(const Duration(minutes: 5)),
  expiresAt: expiresAt,
);

/// Mounts the real composer with the host's card state, then delivers the
/// session snapshot the toolbar reads its own model from.
Future<void> _mount(
  WidgetTester tester, {
  HighspeedCardController? highspeed,
}) async {
  final t = FakeTransport();
  final port = FakePort();
  final clock = FakeClock();
  final c = ProviderContainer(
    overrides: [
      conversationTransportProvider.overrideWithValue(t),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(catalog),
    ],
  );
  addTearDown(c.dispose);
  tester.view.physicalSize = const Size(780, 1400);
  tester.view.devicePixelRatio = 2;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevComposerView(
              composerKey: key,
              labels: _labels(),
              highspeed: highspeed,
            ),
          ),
        ),
      ),
    ),
  );
  await tester.pump();
  await tester.pump();
  t.onFrame?.call(
    'sub1',
    ConversationFrame.snapshot(
      snapshotWith(settings: sessionSettings('zai', 'glm')),
      toSeq: 1,
    ),
  );
  await tester.pump();
  clock.flushFrames();
  await tester.pump();
}

void main() {
  group('remaining time', () {
    test('is HH:MM:SS, rounded up to the next whole second', () {
      expect(
        formatHighspeedRemaining(
          const Duration(hours: 1, minutes: 2, seconds: 3),
        ),
        '01:02:03',
      );
      // 0.7s left is still a second on the clock, never 00:00:00.
      expect(
        formatHighspeedRemaining(const Duration(milliseconds: 700)),
        '00:00:01',
      );
      expect(
        formatHighspeedRemaining(const Duration(milliseconds: 59_999)),
        '00:01:00',
      );
    });

    test('never runs backwards', () {
      expect(formatHighspeedRemaining(Duration.zero), '00:00:00');
      expect(formatHighspeedRemaining(const Duration(seconds: -5)), '00:00:00');
    });

    test('the absolute expiry is the local wall clock', () {
      final at = DateTime(2026, 12, 8, 19, 4, 30);
      expect(formatHighspeedClock(at), '19:04');
    });
  });

  group('the toolbar', () {
    testWidgets('with no card yet: the ordinary model pill, nothing else', (
      tester,
    ) async {
      final api = _Api();
      final hs = HighspeedCardController(api: api);
      await _mount(tester, highspeed: hs);

      expect(find.text('GLM-4.6'), findsOneWidget);
      expect(find.byKey(indicatorKey), findsNothing);
      expect(find.byKey(countdownKey), findsNothing);

      await tester.pumpWidget(const SizedBox());
    });

    testWidgets('a draw in flight is not a card', (tester) async {
      final api = _Api(drawing: true);
      final hs = HighspeedCardController(api: api);
      await hs.load();
      await _mount(tester, highspeed: hs);

      expect(find.text('GLM-4.6'), findsOneWidget);
      expect(find.byKey(indicatorKey), findsNothing);
      expect(find.byKey(countdownKey), findsNothing);

      await tester.pumpWidget(const SizedBox());
    });

    testWidgets('a live card: the indicator replaces the pill, the countdown '
        'states the time left', (tester) async {
      var now = DateTime(2026, 12, 8, 19, 0, 0);
      final api = _Api(
        card: _card(expiresAt: now.add(const Duration(seconds: 90))),
      );
      final hs = HighspeedCardController(api: api, clock: () => now);
      await hs.load();
      await _mount(tester, highspeed: hs);

      expect(find.byKey(indicatorKey), findsOneWidget);
      expect(find.text('GLM-4.6-HS Highspeed'), findsOneWidget);
      // The model picker is gone: the card decides the model for its turn.
      expect(find.text('GLM-4.6'), findsNothing);
      expect(find.text('00:01:30'), findsOneWidget);

      // One second later the countdown has moved, read off the controller's own
      // clock rather than a second timer of its own.
      now = now.add(const Duration(seconds: 1));
      await tester.pump(const Duration(seconds: 1));
      expect(find.text('00:01:29'), findsOneWidget);

      await tester.pumpWidget(const SizedBox());
    });

    testWidgets('a card that expires mid-turn leaves `active` from the surface '
        'and is invalidated once', (tester) async {
      var now = DateTime(2026, 12, 8, 19, 0, 0);
      final api = _Api(
        card: _card(expiresAt: now.add(const Duration(seconds: 2))),
      );
      final hs = HighspeedCardController(api: api, clock: () => now);
      await hs.load();
      await _mount(tester, highspeed: hs);
      expect(find.byKey(indicatorKey), findsOneWidget);

      now = now.add(const Duration(seconds: 3));
      await tester.pump(const Duration(seconds: 1));
      await tester.pump();

      expect(hs.phase, HighspeedCardPhase.expired);
      expect(api.invalidated, ['card-1']);
      expect(find.byKey(indicatorKey), findsNothing);
      expect(find.byKey(countdownKey), findsNothing);
      // Back to the session's own model, which is what the next turn runs on.
      expect(find.text('GLM-4.6'), findsOneWidget);

      await tester.pumpWidget(const SizedBox());
    });

    testWidgets('without card state the toolbar is exactly what it was', (
      tester,
    ) async {
      await _mount(tester);

      expect(find.text('GLM-4.6'), findsOneWidget);
      expect(find.byKey(indicatorKey), findsNothing);
      expect(find.byKey(countdownKey), findsNothing);

      await tester.pumpWidget(const SizedBox());
    });
  });
}
