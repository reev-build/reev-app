import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_test_support/testing.dart';

import 'fakes.dart';

/// The delegates the app installs (app/lib/app.dart:108). The composer draws
/// its own copy from the catalog, so a mount without them draws keys; every
/// test that is not about that path gets them.
const _appDelegates = <LocalizationsDelegate<dynamic>>[
  ...ReevL10n.localizationsDelegates,
  ...GlobalMaterialLocalizations.delegates,
];

const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');
const key = ComposerKey(ws, scope, 's1');

const catalog = ModelCatalog([
  ProviderOption('zai', 'Z.ai'),
  ProviderOption('oa', 'OpenAI'),
], [
  ModelOption('zai', 'glm', 'GLM-4.6', thoughtLevels: ['Off', 'Low', 'Medium', 'High']),
  ModelOption('oa', 'g5', 'GPT-5'),
]);

/// The composer's labels, from the same bundle the app builds. The file used
/// to re-type every string, and three of them were wrong: heldTitle carried
/// 'Queued messages are paused' and the two buttons 'Clear queue and send' and
/// 'Keep queue and send', all catalog strings with no call site. The shipped
/// builder serves both languages, so the ar/en pair this file needs is two
/// calls, not a hand-kept table.
ComposerLabels labels(bool ar) =>
    composerLabelsFrom(lookupReevL10n(Locale(ar ? 'ar' : 'en')));

class H {
  H({ConversationSnapshot? snap, this.mentions = const MentionCatalog(), ModelCatalog? models, SpeechInputGateway? speech, this.onManageModels, this.onReconnect, bool offline = false, FakePort? portOverride, this.highspeed}) {
    port = portOverride ?? FakePort();
    c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(t),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(models ?? catalog),
      mentionCatalogProvider.overrideWithValue(mentions),
      if (speech != null) speechInputGatewayProvider.overrideWithValue(speech),
      if (offline)
        composerNetworkGateProvider
            .overrideWithValue(const ComposerNetworkGate(offline: true)),
    ]);
    this.snap = snap ?? snapshotWith();
  }
  final MentionCatalog mentions;
  final VoidCallback? onManageModels;
  final VoidCallback? onReconnect;
  final HighspeedCardController? highspeed;
  final t = FakeTransport();
  late final FakePort port;
  final clock = FakeClock();
  late final ProviderContainer c;
  late final ConversationSnapshot snap;
  int menuOpened = 0;
  /// The client actions the view handed the app (delta-39): the view consumes
  /// the flow's `clientAction` on every change, so a test reads them here.
  final actions = <Map<String, dynamic>>[];

  Future<void> mount(WidgetTester tester,
      {bool dark = true, TextDirection dir = TextDirection.ltr, double scale = 1, double width = 390, double height = 700, bool usage = false, List<LocalizationsDelegate<dynamic>>? delegates, Locale? locale, ComposerLabels? labelsOverride}) async {
    tester.view.physicalSize = Size(width * 2, height * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    if (usage) c.read(taskRuntimeProvider(TaskKey(ws, 's1')).notifier).setUsage(const TaskUsage(used: 12345, size: 200000));
    await tester.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        debugShowCheckedModeBanner: false,
        locale: locale,
        supportedLocales: ReevL10n.supportedLocales,
        localizationsDelegates: delegates ?? _appDelegates,
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
          child: Directionality(textDirection: dir, child: child!),
        ),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposerView(
                composerKey: key,
                labels: labelsOverride ?? labels(dir == TextDirection.rtl),
                onManageModels: onManageModels,
                onReconnect: onReconnect,
                onModelMenuOpened: () => menuOpened++,
                onClientAction: actions.add,
                highspeed: highspeed,
              ),
            ),
          ),
        ),
      ),
    ));
    await tester.pump();
    await tester.pump();
    t.onFrame?.call('sub1', ConversationFrame.snapshot(snap, toSeq: 1));
    await tester.pump();
    clock.flushFrames();
    await tester.pump();
  }

}

/// A session whose saved model is the levelled zai/glm the catalog above
/// carries, so the composer has a submit selection to hand the card.
Map<String, dynamic> _levelledSettings() => {
      'model': {
        'current': {
          'ref': {'providerId': 'zai', 'modelId': 'glm'},
        },
        'available': [
          {
            'ref': {'providerId': 'zai', 'modelId': 'glm'},
            'label': 'GLM-4.6',
            'reasoning': {
              'levels': [
                {'value': 'low', 'label': 'Low'},
                {'value': 'high', 'label': 'High'},
              ],
            },
          },
        ],
      },
      'thoughtLevel': {'current': 'high'},
    };

/// The highspeed service, answering accelerated with the copy's shape.
class _HsApi implements HighspeedCardApi {
  final prepares = <Map<String, Object?>>[];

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
  }) async {
    prepares.add(
        {'providerId': providerId, 'model': model, 'reasoningLevel': reasoningLevel});
    return HighspeedPrepareResult(
      kind: 'accelerated',
      card: HighspeedCard(
        cardId: 'c1',
        taskId: taskId,
        provider: 'account:zai-highspeed-card',
        model: 'glm-x',
        issuedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
        expiresAt: DateTime.fromMillisecondsSinceEpoch(600000, isUtc: true),
      ),
      execution: const {
        'modelSelection': {
          'providerId': 'account:zai-highspeed-card',
          'modelId': 'glm-x',
        },
        'requestAuth': {'scheme': 'card', 'token': 't0k'},
        'selectionFallback': {'mode': 'session'},
      },
    );
  }

  @override
  Future<bool> invalidateCard(String cardId) async => true;

  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}

class _FakeSpeech implements SpeechInputGateway {
  final ctrl = StreamController<SpeechEvent>.broadcast();
  final calls = <String>[];
  bool canListen = true;

  @override
  Future<SpeechAvailability> available() async =>
      SpeechAvailability(available: canListen, onDevice: true);

  @override
  Stream<SpeechEvent> get events => ctrl.stream;

  @override
  Future<void> listen({String? languageTag, bool onDeviceOnly = false}) async =>
      calls.add('listen:${languageTag ?? ''}');

  @override
  Future<void> stop() async => calls.add('stop');

  @override
  Future<void> cancel() async => calls.add('cancel');
}

Finder btn(String label) => find.bySemanticsLabel(label);

/// The most a composer master may differ from its render, as a fraction of the
/// image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%).
///
/// The composer is the surface a person types into all day: the field, the
/// attachment strip, the model menu and the send circle, at three widths and
/// both directions. The effort pill inside it already bounds its own masters at
/// this number; these are the frames around it, and at the framework default of
/// 0.01 a control could move or a label could drop out and the compare would
/// still pass.
const double composerGoldenTolerance = 0.0001;

void main() {
  setUpAll(() => useBoundedGolden('test/view_test.dart',
      tolerance: composerGoldenTolerance));
  testWidgets('typing then Send: optimistic clear, port called, field empty', (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'ship it');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.text, 'ship it');
    expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, '');
  });

  testWidgets('a send mid-composition sends the word the person can see',
      (tester) async {
    final h = H();
    await h.mount(tester);
    final field = find.byType(TextField);
    await tester.enterText(field, 'مرحبا بالع');
    await tester.pump();
    // An Arabic IME keeps the last word in a composing region until it is
    // committed; the send circle must commit it rather than ship it open or
    // swallow the tap.
    tester.testTextInput.updateEditingValue(const TextEditingValue(
      text: 'مرحبا بالع',
      selection: TextSelection.collapsed(offset: 10),
      composing: TextRange(start: 6, end: 10),
    ));
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.text, 'مرحبا بالع');
    expect(tester.widget<TextField>(field).controller!.text, '');
  });

  for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
    testWidgets('order: field above the row, attach on the start side of send (${dir.name})',
        (tester) async {
      final h = H();
      await h.mount(tester, dir: dir);
      final l = labels(dir == TextDirection.rtl);
      final field = tester.getRect(find.byType(TextField));
      final attach = tester.getRect(find.bySemanticsLabel(l.attach));
      final send = tester.getRect(find.bySemanticsLabel(l.send));
      expect(field.bottom, lessThanOrEqualTo(attach.top),
          reason: 'the field is above the control row');
      if (dir == TextDirection.ltr) {
        expect(attach.left, lessThan(send.left),
            reason: 'ltr: attach sits before send');
      } else {
        expect(attach.left, greaterThan(send.left),
            reason: 'rtl: the row mirrors, so attach sits to the right of send');
      }
    });
  }

  for (final dark in [true, false]) {
    testWidgets('picks up the Reev ${dark ? 'dark' : 'light'} theme from material_ui (no explicit overrides)',
        (tester) async {
      final h = H();
      await h.mount(tester, dark: dark);
      final ctx = tester.element(find.byType(ReevComposer));
      final expected = dark ? ReevColors.zaiDark : ReevColors.zaiLight;
      expect(ctx.colors.background, expected.background);
      expect(ReevColors.zaiDark.background == ReevColors.zaiLight.background, isFalse);
      // The ancestor Theme is material_ui's and carries the Reev extension.
      expect(Theme.of(ctx).extension<ReevColors>(), isNotNull);
      expect(Theme.of(ctx).brightness, dark ? Brightness.dark : Brightness.light);
      // The rendered scaffold actually paints the matching background.
      final scaffold = tester.widget<Scaffold>(find.byType(Scaffold));
      expect(scaffold.backgroundColor ?? Theme.of(ctx).scaffoldBackgroundColor, isNotNull);
    });
  }

  testWidgets('send disabled while empty', (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.tap(btn('Send'), warnIfMissed: false);
    await tester.pump();
    expect(h.port.sent, isEmpty);
  });

  testWidgets('running with empty draft shows Stop; button and Esc stop; typing flips to Send', (tester) async {
    final h = H(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await h.mount(tester);
    expect(btn('Stop'), findsOneWidget);
    await tester.tap(btn('Stop'));
    await tester.pump();
    expect(h.port.stops, ['s1']);
    await tester.tap(find.byType(TextField));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(h.port.stops.length, 2);
    await tester.enterText(find.byType(TextField), 'next');
    await tester.pump();
    expect(btn('Send'), findsOneWidget);
    expect(btn('Stop'), findsNothing);
  });

  testWidgets('text sent during a live turn steers it: the request carries guide', (tester) async {
    // What Ahmed sees: a message typed while a turn is running reaches that
    // turn as guidance instead of waiting for the turn to end (or being
    // dropped on a stop). This is the link that was missing: the view
    // derives the delivery from the live snapshot, so the assertion is on
    // the SendTextRequest the port receives, not on flow arguments.
    final h = H(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'steer left');
    await tester.pump();
    expect(btn('Send'), findsOneWidget); // typing flips Stop to Send
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.text, 'steer left');
    expect(h.port.sent.single.delivery, Delivery.guide);
  });

  testWidgets('a held press during a live turn queues that one message', (tester) async {
    // The phone translation of the reference's Ctrl/Cmd-at-send inversion
    // (usePrimaryFollowupModifier): the same send button, held, delivers to
    // the queue instead of steering, for that one message only.
    final h = H(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'park this');
    await tester.pump();
    expect(btn('Send'), findsOneWidget);
    await tester.longPress(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.text, 'park this');
    expect(h.port.sent.single.delivery, Delivery.queue);
  });

  testWidgets('a held press with no live turn is an ordinary send', (tester) async {
    // Nothing to invert when no turn is running: the gesture must not invent
    // a queue for a message that has nothing to wait behind.
    final h = H();
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'fresh');
    await tester.pump();
    await tester.longPress(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.delivery, Delivery.startNow);
  });

  testWidgets('the same send with no live turn starts a fresh one: startNow', (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'fresh');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.delivery, Delivery.startNow);
  });

  testWidgets('failed send restores the text and shows the error', (tester) async {
    final h = H();
    h.port.sendError = StateError('net');
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'retry me');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    await tester.pump();
    expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, 'retry me');
    expect(find.byKey(const ValueKey('composer-error')), findsOneWidget);
  });

  test('send error line: own strings per known cause, generic + isolated reason otherwise', () {
    final en = labels(false);
    final ar = labels(true);
    expect(sendErrorText(en, 'blocked', 'x'), 'Not allowed right now.');
    expect(sendErrorText(en, 'connection', 'x'), 'Connection lost. Reconnecting…');
    expect(sendErrorText(ar, 'connection', 'x'), 'انقطع الاتصال. جارٍ إعادة الاتصال…');
    expect(sendErrorText(en, 'noWorkspace', null), 'No folder selected for this chat.');
    expect(sendErrorText(en, 'transport', 'Bad state: boom'),
        'Could not send. Your text is restored. (\u2066Bad state: boom\u2069)');
    expect(sendErrorText(ar, 'transport', null), 'تعذّر الإرسال. تمت استعادة نصك.');
  });

  // Row 16: the reference's failure banner dismisses, and for a connection
  // failure it offers Reconnect instead of Retry (ChatErrorBanner.tsx:421-444).
  testWidgets('an offline send offers Reconnect, not Retry, and Dismiss closes it', (tester) async {
    var reconnects = 0;
    final h = H(offline: true, onReconnect: () => reconnects++);
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'send me');
    await tester.pump();
    await tester.tap(btn('Send'), warnIfMissed: false);
    await tester.pump();
    expect(find.byKey(const ValueKey('composer-error')), findsOneWidget);
    expect(find.text('Reconnect'), findsOneWidget);
    expect(find.text('Retry'), findsNothing);
    await tester.tap(find.text('Reconnect'));
    await tester.pump();
    expect(reconnects, 1);
    await tester.tap(find.byTooltip('Dismiss error'));
    await tester.pump();
    expect(find.byKey(const ValueKey('composer-error')), findsNothing);
  });

  testWidgets('a failed send keeps Retry and the banner dismisses', (tester) async {
    final h = H();
    h.port.sendError = StateError('net');
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'retry me');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    await tester.pump();
    expect(find.byKey(const ValueKey('composer-error')), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
    expect(find.text('Reconnect'), findsNothing);
    await tester.tap(find.byTooltip('Dismiss error'));
    await tester.pump();
    expect(find.byKey(const ValueKey('composer-error')), findsNothing);
    // Dismissing the line does not eat the draft.
    expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, 'retry me');
  });

  testWidgets('failed send shows the reason suffix in the composer line', (tester) async {
    final h = H();
    h.port.sendError = StateError('net down');
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'x');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    await tester.pump();
    final banner =
        tester.widget<ReevBanner>(find.byKey(const ValueKey('composer-error')));
    expect(banner.kind, ReevBannerKind.destructive);
    expect(banner.message, contains('Bad state: net down'));
  });

  testWidgets('slash suggestions from workspace config insert a command chip', (tester) async {
    final h = H();
    h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
      {'name': 'compact', 'description': 'Compact'},
      {'name': 'review', 'description': 'Review'},
    ]);
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), '/co');
    await tester.pump();
    expect(find.text('compact'), findsOneWidget);
    expect(find.text('review'), findsNothing);
    await tester.tap(find.text('compact'));
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.plainText, '/compact ');
    expect(ctl.chips.single.kind, ReevChipKind.command);
  });

  testWidgets('/ opens at the start of a line and lists commands, skills, agents', (tester) async {
    final h = H(mentions: const MentionCatalog(subagents: [MentionEntry('explore', 'explore', description: 'Explore code')]));
    h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
      {'name': 'compact', 'description': 'Compact'},
      {'name': 'pdf', 'description': 'PDF', 'kind': 'skill'},
    ]);
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'see /co');
    await tester.pump();
    expect(find.text('compact'), findsNothing);
    await tester.enterText(find.byType(TextField), 'x\n/');
    await tester.pump();
    expect(find.text('Commands'), findsOneWidget);
    expect(find.text('compact'), findsOneWidget);
    // One panel, three groups: a skill is reachable from `/` (the reference's
    // SlashCommandPlugin), not only from `$`.
    expect(find.text('Skills'), findsOneWidget);
    expect(find.text('pdf'), findsOneWidget);
    expect(find.text('Agents'), findsOneWidget);
    await tester.tap(find.text('explore'));
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips.single.kind, ReevChipKind.subagent);
    expect(serializeComposerMarkdown(ctl), 'x\n@explore ');
  });

  testWidgets(r'$ opens skills only, inserts a skill chip with its path', (tester) async {
    final h = H();
    h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
      {'name': 'compact', 'description': 'Compact'},
      {'name': 'pdf', 'description': 'PDF', 'kind': 'skill', 'path': '/s/pdf/SKILL.md'},
    ]);
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), r'use $p');
    await tester.pump();
    expect(find.text('Skills'), findsOneWidget);
    expect(find.text('compact'), findsNothing);
    await tester.tap(find.text('pdf'));
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips.single.kind, ReevChipKind.skill);
    expect(serializeComposerMarkdown(ctl), r'use [$pdf](/s/pdf/SKILL.md) ');
  });

  testWidgets('@ groups plugins, files, sessions; conflicting plugin is visible but not selectable', (tester) async {
    final h = H(mentions: const MentionCatalog(plugins: [
      MentionEntry('gh@mk', 'github', description: 'long desc'),
      MentionEntry('gh2@mk', 'github2', disabledReason: 'Name conflicts'),
    ], sessions: [
      MentionEntry('sess_1', 'Fix login'),
    ]));
    h.port.files = const [FileHit('/w/lib/main.dart')];
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), '@');
    await tester.pump(const Duration(milliseconds: 200));
    await tester.pump();
    for (final t in ['Plugins', 'github', 'github2']) {
      expect(find.text(t), findsOneWidget, reason: t);
    }
    await tester.tap(find.text('github2'));
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips, isEmpty);
    await tester.tap(find.text('github'));
    await tester.pump();
    expect(serializeComposerMarkdown(ctl), '[@github](plugin://gh@mk) ');
  });

  testWidgets('keyboard: arrows move (wrapping), Enter picks, Esc closes', (tester) async {
    final h = H();
    h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
      {'name': 'aa', 'description': ''},
      {'name': 'ab', 'description': ''},
    ]);
    await h.mount(tester);
    await tester.tap(find.byType(TextField));
    await tester.enterText(find.byType(TextField), '/a');
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowUp); // wraps to last
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips.single.label, 'ab');
    await tester.enterText(find.byType(TextField), '/a');
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(find.byType(ReevPillRow), findsNothing);
  });

  testWidgets('context usage ring shows with usage, hidden without, popup has the summary and 44px hit', (tester) async {
    final h0 = H();
    await h0.mount(tester);
    expect(find.byKey(const ValueKey('context-usage')), findsNothing);
    await tester.pumpWidget(const SizedBox());
    await tester.pump(const Duration(seconds: 1));
    final h = H();
    await h.mount(tester, usage: true);
    final ring = find.byKey(const ValueKey('context-usage'));
    expect(tester.getSize(ring).height, greaterThanOrEqualTo(44));
    await tester.tap(ring);
    await tester.pumpAndSettle();
    expect(find.text('12.3K/200K (6.2%)'), findsOneWidget);
    expect(find.text('Context windows'), findsOneWidget);
  });

  testWidgets('@ suggestions come from the file search port', (tester) async {
    final h = H();
    h.port.files = const [FileHit('/w/lib/main.dart')];
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), '@ma');
    await tester.pump(const Duration(milliseconds: 200));
    await tester.pump();
    expect(find.text('main.dart'), findsOneWidget);
    await tester.tap(find.text('main.dart'));
    await tester.pump();
    final ctl = tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips.single.kind, ReevChipKind.file);
    expect(ctl.plainText, '@main.dart ');
    // Sending puts the mention inside the wire text with its path (no mention field on the wire).
    await tester.enterText(find.byType(TextField), '${ctl.text}explain');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.text, '[main.dart](/w/lib/main.dart) explain');
  });

  testWidgets('model menu changes selection in the draft; thought slider writes thought', (tester) async {
    final h = H();
    await h.mount(tester);
    expect(find.text('GLM-4.6'), findsOneWidget);
    // The thought level is its own pill: changing it writes the draft's level.
    expect(find.bySemanticsLabel('Thinking: High'), findsOneWidget);
    await tester.tap(find.bySemanticsLabel('Thinking: High'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Low').last);
    await tester.pumpAndSettle();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection!['thought'], 1);
    // The model menu has two levels: providers first, then that provider's models.
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    expect(find.text('Z.ai'), findsOneWidget);
    expect(find.text('OpenAI'), findsOneWidget);
    expect(find.text('GPT-5'), findsNothing);
    await tester.tap(find.text('OpenAI'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('composer.menu.back')), findsOneWidget);
    await tester.tap(find.text('GPT-5'));
    await tester.pumpAndSettle();
    final sel = h.c.read(composerDraftProvider(scope)).modelSelection!;
    expect((sel['providerId'], sel['modelId']), ('oa', 'g5'));
    expect(find.byType(ReevThoughtSlider), findsNothing);
    expect(find.bySemanticsLabel(RegExp('^Thinking')), findsNothing); // GPT-5 has no thought levels
  });

  testWidgets('a refused switch puts the pill back and says why', (tester) async {
    final h = H(
        snap: snapshotWith(
            settings: sessionSettings('zai', 'glm'), revision: 7));
    await h.mount(tester);
    h.t.commandAcks.add(CommandAckResult('cmd-1', 'rejected', 7,
        reasonCode: 'model.notInProvider',
        message: 'unknown model for provider'));
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('OpenAI'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('GPT-5'));
    await tester.pumpAndSettle();
    // The pill is back on what the draft held: the session never took the pick.
    expect(h.c.read(composerDraftProvider(scope)).modelSelection!['modelId'], 'glm');
    expect(find.text('GLM-4.6'), findsOneWidget);
    // And the refusal is a line he can read, in the host's own words, instead
    // of a tap that looks like it never registered.
    expect(
        tester
            .widget<Text>(find.byKey(const ValueKey('composer-model-error')))
            .data,
        '\u2068Model switch refused. (\u2066unknown model for provider\u2069)\u2069');

    // The next pick retires the line.
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Z.ai'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('GLM-4.6').last);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('composer-model-error')), findsNothing);
  });

  testWidgets('the provider holding the current model is checked, not only tinted',
      (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    // Provider level: Z.ai holds the selection, OpenAI does not. A model row is
    // checked in the level below; the provider row was tinted and bold only.
    expect(find.text('Z.ai'), findsOneWidget);
    expect(find.text('OpenAI'), findsOneWidget);
    expect(find.byIcon(Icons.check), findsOneWidget);
  });

  testWidgets('the manage-models row is announced once, not twice',
      (tester) async {
    final h = H(models: const ModelCatalog([], []), onManageModels: () {});
    // No catalog on purpose: the row's text is then the host's own label
    // (ComposerLabels.model), which is what this assertion reads. With the
    // catalog installed the same row draws chatToolbarModelManageModels, so the
    // duplicate-announcement check would be asserting the catalog's wording
    // instead of the thing it is about.
    await h.mount(tester, delegates: const []);
    await tester.pump();
    expect(find.byKey(const ValueKey('composer.manageModels')), findsOneWidget);
    // The row's own Text carries the label; a Semantics(label:) on top of it
    // made the node read "Model\nModel" on a fresh install.
    expect(find.bySemanticsLabel('Model'), findsOneWidget);
  });
  // Row 30: the context popup offers the compression command the reference
  // sends from it (contextUsage.tsx:237 getContextCompressionCommand ->
  // "/compact"), and sending it must not eat the draft.
  testWidgets('the context popup sends /compact and keeps the draft', (tester) async {
    final h = H();
    await h.mount(tester,
        usage: true,
        delegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ]);
    await tester.enterText(find.byType(TextField), 'half written');
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('context-usage')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('context-compress')), findsOneWidget);
    expect(find.text('Compress'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('context-compress')));
    await tester.pumpAndSettle();
    expect(h.port.sent.single.text, '/compact');
    expect(tester.widget<TextField>(find.byType(TextField)).controller!.text,
        'half written');
  });

  // Row 17: with many models the reference filters by typing
  // (ComposerModelMenu.tsx:225-290 @82a618d4), with a clear button and an empty
  // line. The strings are catalog keys, so this also proves the search row only
  // appears where a locale is installed.
  testWidgets('the model menu filters as you type, clears, and says when nothing matches', (tester) async {
    final h = H();
    await h.mount(tester,
        delegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ]);
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('composer.menu.search')), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('composer.menu.search')), 'gpt');
    await tester.pump();
    expect(find.text('GPT-5'), findsOneWidget);
    // The pill trigger still names the current model; the list is filtered.
    expect(find.text('GLM-4.6'), findsOneWidget);
    await tester.enterText(find.byKey(const ValueKey('composer.menu.search')), 'zzz');
    await tester.pump();
    expect(find.byKey(const ValueKey('composer.menu.search.empty')), findsOneWidget);
    expect(find.text('No models found'), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('composer.menu.search.clear')));
    await tester.pump();
    expect(find.byKey(const ValueKey('composer.menu.search.empty')), findsNothing);
    expect(find.text('Z.ai'), findsOneWidget);
  });

  testWidgets('a model picked from the search results is selected', (tester) async {
    final h = H();
    await h.mount(tester,
        delegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ]);
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('composer.menu.search')), 'gpt');
    await tester.pump();
    await tester.tap(find.text('GPT-5'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('composer.menu.search')), findsNothing);
    expect(find.text('GPT-5'), findsOneWidget);
  });

  testWidgets('held queue asks in a modal that states the count; Keep sends with disposition', (tester) async {
    final h = H(snap: snapshotWith(mode: 'choice', queue: ['q1']));
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'go on');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pumpAndSettle();
    // Row 15: a modal, and it says how many queued messages the send drops.
    expect(find.byType(Dialog), findsOneWidget);
    expect(find.byKey(const ValueKey('composer-held')), findsOneWidget);
    expect(find.textContaining('1 previously queued message?'), findsOneWidget);
    expect(h.port.sent, isEmpty);
    await tester.tap(find.text(labels(false).heldKeep));
    await tester.pumpAndSettle();
    expect(h.port.sent.single.heldDisposition, HeldDisposition.keepQueueAndSend);
    expect(find.byKey(const ValueKey('composer-held')), findsNothing);
    expect(find.byType(Dialog), findsNothing);
  });

  // The English stand-in that shipped first is gone: the sentence comes from
  // chat.queue.sendConfirm.description, whose Arabic is a six-category ICU
  // plural. Eleven is the many form, three the few form, two the dual.
  testWidgets('the held confirmation speaks the catalog Arabic, plural and all', (tester) async {
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final h = H(snap: snapshotWith(mode: 'choice', queue: List.generate(11, (i) => 'q$i')));
    await h.mount(tester,
        dir: TextDirection.rtl,
        locale: const Locale('ar'),
        delegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        labelsOverride: composerLabelsFrom(ar));
    await tester.enterText(find.byType(TextField), 'go on');
    await tester.pump();
    await tester.tap(btn(ar.chatSend));
    await tester.pump();
    await tester.pumpAndSettle();
    expect(find.text(ar.chatQueueSendConfirmTitle), findsOneWidget);
    expect(find.text(ar.chatQueueSendConfirmDescription(11)), findsOneWidget);
    // Not the few form that 3 would pick, and not the English sentence.
    expect(find.text(ar.chatQueueSendConfirmDescription(3)), findsNothing);
    expect(find.textContaining('previously queued'), findsNothing);
  });

  testWidgets('the held confirmation counts every queued message it would drop', (tester) async {
    final h = H(snap: snapshotWith(mode: 'choice', queue: ['q1', 'q2', 'q3']));
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'go on');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pumpAndSettle();
    expect(find.textContaining('3 previously queued messages?'), findsOneWidget);
    // Closing it sends nothing and leaves the draft alone.
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(h.port.sent, isEmpty);
    expect(find.byType(Dialog), findsNothing);
    expect(find.byKey(const ValueKey('composer-held')), findsNothing);
  });

  testWidgets('attachments: uploaded strip, failed upload blocks send', (tester) async {
    final h = H();
    await h.mount(tester);
    final flow = h.c.read(composerFlowProvider(key).notifier);
    await tester.enterText(find.byType(TextField), 'with files');
    await flow.addAttachment('a', 'notes.md');
    await flow.addAttachment('b', 'bad.zip');
    await tester.pump();
    expect(find.text('notes.md'), findsOneWidget);
    expect(find.text('bad.zip'), findsOneWidget);
    await tester.tap(btn('Send'), warnIfMissed: false);
    await tester.pump();
    expect(h.port.sent, isEmpty);
  });

  testWidgets('too-large upload shows its own text; generic failure does not', (tester) async {
    final h = H();
    await h.mount(tester);
    final flow = h.c.read(composerFlowProvider(key).notifier);
    await flow.addAttachment('b', 'bad.zip');
    await tester.pump();
    expect(find.byKey(const ValueKey('composer-attachment-too-large')), findsNothing);
    await flow.addAttachment('c', 'huge.bin');
    await tester.pump();
    // The reason lives on the failed chip now, not in a line above the strip:
    // assert both halves, so a chip that says nothing cannot pass this.
    expect(find.byKey(const ValueKey('composer-attachment-too-large')), findsNothing);
    expect(
      find.descendant(
        of: find.byType(ReevAttachmentStrip),
        matching: find.text('File is too large. The limit is 20 MB.'),
      ),
      findsOneWidget,
    );
  });

  testWidgets('an external insert keeps the chip already in the field',
      (tester) async {
    final h = H();
    await h.mount(tester);
    final ctrl = tester.widget<TextField>(find.byType(TextField)).controller!
        as ReevComposerController;
    ctrl.insertChip(
        const ReevComposerChip(kind: ReevChipKind.command, label: 'plan'));
    await tester.pump();
    expect(ctrl.chips, hasLength(1));
    final bus = h.c.read(composerCommandBusProvider);
    bus.requestInsert(const ComposerInsert('hello '));
    await tester.pump();
    await tester.pump();
    // The insert lands in the existing text; the chip the user placed is
    // still a chip, not a serialized markdown string.
    expect(ctrl.chips, hasLength(1));
    expect(ctrl.chips.single.label, 'plan');
    expect(ctrl.plainText.contains('hello '), isTrue);
  });

  for (final width in [390.0, 412.0, 430.0]) {
    for (final scale in [1.0, 2.0]) {
      testWidgets(
        'attachments strip stays outside the card; composer keeps natural size w$width x$scale',
        (tester) async {
          final h = H(snap: snapshotWith(canStop: false));
          await h.mount(tester, width: width, scale: scale);
          final flow = h.c.read(composerFlowProvider(key).notifier);
          double height() => tester.getSize(find.byType(ReevComposer)).height;
          final h0 = height();
          expect(find.byType(ReevAttachmentStrip), findsNothing);
          await flow.addAttachment(
            'a0',
            'a-very-long-attachment-file-name-for-testing.png',
          );
          await tester.pump();
          // The composer itself never changes size; the strip sits above it.
          expect(height(), h0);
          final strip = find.byType(ReevAttachmentStrip);
          expect(strip, findsOneWidget);
          expect(
            tester.getBottomLeft(strip).dy,
            lessThanOrEqualTo(tester.getTopLeft(find.byType(ReevComposer)).dy),
          );
          for (var i = 1; i < 8; i++) {
            await flow.addAttachment(
              'a$i',
              i.isEven ? 'photo-$i.png' : 'document-$i.pdf',
            );
          }
          await tester.pump();
          expect(height(), h0);
          expect(strip, findsOneWidget);
          // Typing grows the field up to the maxLines cap, then it scrolls
          // (original behaviour, restored).
          await tester.enterText(
            find.byType(TextField),
            List.filled(8, 'line').join('\n'),
          );
          await tester.pump();
          final h8 = height();
          expect(h8, greaterThan(h0));
          await tester.enterText(
            find.byType(TextField),
            List.filled(30, 'line').join('\n'),
          );
          await tester.pump();
          expect(height(), h8);
          expect(tester.takeException(), isNull);
        },
      );
    }
  }

  testWidgets('external insert (ComposerCommandBus) fills the composer; prepend-if-missing is idempotent',
      (tester) async {
    final h = H();
    await h.mount(tester);
    final bus = h.c.read(composerCommandBusProvider);
    bus.requestInsert(const ComposerInsert('/plan ', mode: 'prepend-if-missing'));
    await tester.pump();
    await tester.pump();
    String text() => tester.widget<TextField>(find.byType(TextField)).controller!.text;
    expect(text(), '/plan ');
    bus.requestInsert(const ComposerInsert('/plan ', mode: 'prepend-if-missing'));
    await tester.pump();
    expect(text(), '/plan ');
  });

  for (final width in [390.0, 412.0, 430.0]) {
    for (final dark in [true, false]) {
      for (final (dn, dir) in [('ltr', TextDirection.ltr), ('rtl', TextDirection.rtl)]) {
        for (final scale in width == 390 ? [1.0, 2.0] : [1.0]) {
          final name = '${dark ? 'dark' : 'light'}_${dn}_w${width.toInt()}_x$scale';
          testWidgets('golden composer $name', (tester) async {
            final h = H(snap: snapshotWith(canStop: false));
            h.c.read(composerDraftProvider(scope).notifier).setText(dir == TextDirection.rtl ? 'مرحبا بالعالم' : 'hello world');
            await h.mount(tester, dark: dark, dir: dir, scale: scale, width: width);
            final flow = h.c.read(composerFlowProvider(key).notifier);
            await flow.addAttachment('a', 'screen.png');
            await flow.addAttachment('b', 'bad.zip');
            await tester.pump();
            expect(tester.takeException(), isNull);
            await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/composer_$name.png'));
          });
        }
      }
    }
  }

  for (final (dn, dir) in [('ltr', TextDirection.ltr), ('rtl', TextDirection.rtl)]) {
    testWidgets('golden composer many attachments $dn', (tester) async {
      final h = H(snap: snapshotWith(canStop: false));
      h.c.read(composerDraftProvider(scope).notifier).setText(dir == TextDirection.rtl ? 'مرحبا بالعالم' : 'hello world');
      await h.mount(tester, dir: dir, width: 390);
      final flow = h.c.read(composerFlowProvider(key).notifier);
      for (final n in ['screen.png', 'report-final-v2.pdf', 'notes.md', 'bad.zip', 'photo.jpg', 'data.csv']) {
        await flow.addAttachment(n, n);
      }
      await tester.pump();
      await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/composer_many_$dn.png'));
    });
  }

  for (final (dn, dir) in [('ltr', TextDirection.ltr), ('rtl', TextDirection.rtl)]) {
    testWidgets('golden model menu pills $dn', (tester) async {
      final h = H();
      // Mounted with the locale: the model menu's search row draws only when
      // the catalog is installed (its placeholder and empty line are catalog
      // strings, never Dart stand-ins), and a golden of a state the app never
      // has would pass forever.
      await h.mount(tester, dir: dir,
          locale: const Locale('en'),
          delegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ]);
      await tester.tap(find.text('GLM-4.6'));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      // Rows are plain now, not pills: level 1 lists the providers only.
      expect(find.byType(ReevPillRow), findsNothing);
      expect(find.byKey(const ValueKey('composer.menu.search')), findsOneWidget);
      expect(find.text('Z.ai'), findsOneWidget);
      expect(find.text('OpenAI'), findsOneWidget);
      expect(find.text('GPT-5'), findsNothing);
      await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/composer_menu_$dn.png'));
    });
  }

  // The rtl master above is a direction master: English strings mirrored. Its
  // Arabic hint is typed into the harness's own label table, and "High" stays
  // English because no ReevL10n delegate is installed, so
  // thoughtLevelWord(null, ...) returns the raw value. This is the Arabic
  // master as new coverage: the real delegates, the real locale, and the same
  // catalog-derived labels the app passes (home_screen composerLabels).
  testWidgets('golden model menu ar, catalog strings', (tester) async {
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final h = H();
    await h.mount(tester,
        dir: TextDirection.rtl,
        locale: const Locale('ar'),
        delegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        labelsOverride: composerLabelsFrom(ar));
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.text('Z.ai'), findsOneWidget);
    // The word the rtl master shows in English must not survive the catalog.
    expect(find.text('High'), findsNothing);
    await expectLater(find.byType(MaterialApp),
        matchesGoldenFile('goldens/composer_menu_ar.png'));
  });

  for (final dark in [true, false]) {
    for (final (dn, dir) in [('ltr', TextDirection.ltr), ('rtl', TextDirection.rtl)]) {
      for (final trig in ['slash', 'skill', 'at']) {
        testWidgets('golden popup $trig ${dark ? 'dark' : 'light'} $dn 390x844', (tester) async {
          final h = H(mentions: const MentionCatalog(plugins: [
            MentionEntry('gh@mk', 'github', description: 'GitHub'),
            MentionEntry('gh2@mk', 'github-beta', disabledReason: 'Name conflicts'),
          ], sessions: [
            MentionEntry('sess_1', 'Fix login'),
          ], subagents: [
            MentionEntry('explore', 'explore', description: 'Explore code'),
          ]));
          h.port.files = const [FileHit('/w/lib/main.dart'), FileHit('/w/lib/app.dart')];
          h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
            {'name': 'compact', 'description': 'Compact the conversation'},
            {'name': 'review', 'description': 'Review changes'},
            {'name': 'pdf', 'description': 'Read and write PDFs', 'kind': 'skill'},
            {'name': 'frontend', 'description': 'Build UI', 'kind': 'skill'},
          ]);
          await h.mount(tester, dark: dark, dir: dir, height: 844, usage: true);
          await tester.enterText(find.byType(TextField), switch (trig) { 'slash' => '/', 'skill' => r'$', _ => '@' });
          await tester.pump(const Duration(milliseconds: 200));
          await tester.pump();
          expect(tester.takeException(), isNull);
          await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/popup_${trig}_${dark ? 'dark' : 'light'}_$dn.png'));
        });
      }
    }
  }

  testWidgets('golden composer running (stop) rtl', (tester) async {
    final h = H(snap: snapshotWith(canStop: true, mode: 'enqueue'));
    await h.mount(tester, dir: TextDirection.rtl);
    expect(tester.takeException(), isNull);
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('goldens/composer_running_rtl.png'));
  });

  testWidgets('a model with levels offers them beside the model, current one marked',
      (tester) async {
    // Device 48bd2be: levels configured, composer offered none. With levels
    // visible the model is usable: the highest is active by default and the
    // pill changes it.
    final h = H();
    await h.mount(tester);
    expect(find.bySemanticsLabel(RegExp('^Thinking')), findsOneWidget);
    await tester.tap(find.bySemanticsLabel(RegExp('^Thinking')));
    await tester.pumpAndSettle();
    expect(find.text('High'), findsWidgets);
    await tester.tap(find.text('Low').last);
    await tester.pumpAndSettle();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection?['thought'], 1);
  });

  testWidgets('an already-selected model with no level holds the send and asks for one',
      (tester) async {
    // Reference: reasoning has no default level, and an existing selection
    // whose level is missing keeps provider+model with the level cleared -
    // the empty control asks for an explicit choice (modelThoughtOption.ts:
    // 23-27, composerRecent.ts:185-196 @82a618d4). It is NOT auto-filled; the level is
    // applied when a model is picked, not when levels appear later.
    final h = H();
    h.c.read(composerDraftProvider(scope).notifier).update((d) => d.copyWith(
        modelSelection: {'providerId': 'zai', 'modelId': 'glm'}));
    await h.mount(tester);
    await tester.pump();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection?['thought'], isNull);
    // The refusal line is up, and the levels are one tap away in the pill.
    expect(find.text('Choose level'), findsWidgets);
    await tester.tap(find.bySemanticsLabel(RegExp('^Thinking')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Medium').last);
    await tester.pumpAndSettle();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection?['thought'], 2);
  });

  testWidgets('the host can open the model menu (banner action) and the open hook fires',
      (tester) async {
    final h = H();
    await h.mount(tester);
    final handle = h.c.read(composerModelMenuProvider(key));
    expect(handle.open, isNotNull);
    handle.open!();
    await tester.pumpAndSettle();
    // The menu is up: the manage entry is part of it.
    expect(find.text('GLM-4.6'), findsWidgets);
    expect(h.menuOpened, greaterThan(0));
  });

  testWidgets('a single-level model is usable: the level control is there and holds its level',
      (tester) async {
    // Reference: the control is driven by thoughtOption != null, which needs
    // only reasoning.values.length > 0 (modelThoughtOption.ts:16-17 @82a618d4); there is
    // no >= 2 gate anywhere in the toolbar, so a one-option control is parity.
    // This harness mounts the glass composer (no card style), where the level
    // control is its own pill; the card composer's level rows use the same
    // condition (view.dart fold).
    final h = H(models: const ModelCatalog([
      ProviderOption('zai', 'Z.ai'),
    ], [
      ModelOption('zai', 'glm', 'GLM-4.6', thoughtLevels: ['low'], thoughtValues: ['low']),
    ]));
    await h.mount(tester, delegates: const [ReevL10n.delegate]);
    expect(find.bySemanticsLabel(RegExp('^Thinking')), findsOneWidget);
    await tester.tap(find.bySemanticsLabel(RegExp('^Thinking')));
    await tester.pumpAndSettle();
    // The word table's spelling, not the raw level id the catalog carries.
    expect(find.text('Low'), findsWidgets);
  });

  testWidgets('the effort pill names its levels with the word table', (tester) async {
    // Same defect as the picker row, other surface: the catalog's label is the
    // level id, so the pill printed "low"/"high" where the reference prints
    // "Low"/"High" (thoughtLevelLabels.ts, resolved at the control).
    final h = H(models: const ModelCatalog([
      ProviderOption('zai', 'Z.ai'),
    ], [
      ModelOption('zai', 'glm', 'GLM-4.6',
          thoughtLevels: ['low', 'medium', 'high'],
          thoughtValues: ['low', 'medium', 'high'],
          defaultThought: 'medium'),
    ]));
    await h.mount(tester, delegates: const [ReevL10n.delegate]);
    await tester.tap(find.bySemanticsLabel(RegExp('^Thinking')));
    await tester.pumpAndSettle();
    expect(find.text('High'), findsWidgets);
    expect(find.text('Medium'), findsWidgets);
    expect(find.text('high'), findsNothing);
    expect(find.text('medium'), findsNothing);
  });

  testWidgets('a level the word table does not know keeps its provider name',
      (tester) async {
    final h = H(models: const ModelCatalog([
      ProviderOption('zai', 'Z.ai'),
    ], [
      ModelOption('zai', 'glm', 'GLM-4.6',
          thoughtLevels: ['turbo'], thoughtValues: ['turbo']),
    ]));
    await h.mount(tester, delegates: const [ReevL10n.delegate]);
    await tester.tap(find.bySemanticsLabel(RegExp('^Thinking')));
    await tester.pumpAndSettle();
    // Fallback: the provider's own name, never blank and never substituted.
    expect(find.text('turbo'), findsWidgets);
  });

  group('voice input', () {
    testWidgets('the mic is absent when the device cannot dictate', (tester) async {
      final f = _FakeSpeech()..canListen = false;
      final h = H(speech: f);
      await h.mount(tester);
      await tester.pump();
      expect(find.byKey(const ValueKey('composer-mic')), findsNothing);
      expect(f.calls, isEmpty);
    });

    testWidgets('partial fills the draft, final commits, a second tap cancels',
        (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester);
      await tester.pump();
      final mic = find.byKey(const ValueKey('composer-mic'));
      expect(mic, findsOneWidget);
      String field() => tester.widget<TextField>(find.byType(TextField)).controller!.text;

      await tester.tap(mic);
      await tester.pump();
      expect(f.calls, hasLength(1));
      expect(f.calls.single, startsWith('listen:'));

      f.ctrl.add(const SpeechPartial('مرحبا'));
      await tester.pump();
      expect(field(), 'مرحبا');
      // A newer partial replaces the previous hypothesis instead of stacking.
      f.ctrl.add(const SpeechPartial('مرحبا بيك'));
      await tester.pump();
      expect(field(), 'مرحبا بيك');

      f.ctrl.add(const SpeechFinal('مرحبا بيك في ريف'));
      await tester.pump();
      expect(field(), 'مرحبا بيك في ريف');
      expect(f.calls, contains('stop'));

      // Idle again: a new session appends to the draft that is already there.
      await tester.tap(mic);
      await tester.pump();
      expect(f.calls.where((c) => c.startsWith('listen:')), hasLength(2));
      f.ctrl.add(const SpeechPartial(' تاني'));
      await tester.pump();
      expect(field(), 'مرحبا بيك في ريف تاني');

      // Tap again: cancel, and what was transcribed stays editable.
      await tester.tap(mic);
      await tester.pump();
      expect(f.calls, contains('cancel'));
      expect(field(), 'مرحبا بيك في ريف تاني');
    });

    testWidgets('the language tag comes from the app locale', (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester);
      await tester.pump();
      final expected = Localizations.localeOf(
        tester.element(find.byType(ReevComposerView)),
      ).toLanguageTag();
      await tester.tap(find.byKey(const ValueKey('composer-mic')));
      await tester.pump();
      // The locale's own tag, not a fixed 'en': the Arabic case is covered by
      // dictationLanguageTagOf in speech_input_test.
      expect(f.calls.single, 'listen:$expected');
    });

    // A failure has to name its cause. His report was "Voice input failed.
    // (unknown)": one sentence for every cause, and the word unknown where a
    // code should have been. Each cause the bridge can report now has its own
    // line, in the composer's language.
    for (final (name, event, line) in <(String, SpeechFailure, String Function(ComposerLabels))>[
      ('nothing heard', const SpeechFailure('NO_MATCH', 'nothing recognized'),
          (l) => l.speechNoMatch),
      ('silence timed out', const SpeechFailure('SPEECH_TIMEOUT'),
          (l) => l.speechNoMatch),
      ('permission can still be granted',
          const SpeechFailure('PERMISSION_DENIED', 'denied'),
          (l) => l.speechPermission),
      ('permission blocked in settings',
          const SpeechFailure('PERMISSION_DENIED', 'blocked', true),
          (l) => l.speechPermissionBlocked),
      ('no recognizer on the device',
          const SpeechFailure('UNAVAILABLE', 'no speech recognition service'),
          (l) => l.speechNoEngine),
      ('on-device mode unavailable for the language',
          const SpeechFailure('ON_DEVICE_UNAVAILABLE'),
          (l) => l.speechOnDevice),
      ('network unreachable', const SpeechFailure('NETWORK'), (l) => l.speechNetwork),
      ('server dropped the session',
          const SpeechFailure('SERVER_DISCONNECTED'), (l) => l.speechNetwork),
      ('language pack missing', const SpeechFailure('LANGUAGE_UNAVAILABLE'),
          (l) => l.speechLanguage),
      ('microphone held by another app', const SpeechFailure('AUDIO'),
          (l) => l.speechAudio),
      ('recognizer busy', const SpeechFailure('BUSY'), (l) => l.speechBusy),
    ]) {
      testWidgets('a failure names its cause: $name', (tester) async {
        final f = _FakeSpeech();
        final h = H(speech: f);
        await h.mount(tester, dir: TextDirection.rtl, labelsOverride: labels(true));
        await tester.pump();
        await tester.tap(find.byKey(const ValueKey('composer-mic')));
        await tester.pump();
        f.ctrl.add(event);
        await tester.pump();
        final drawn = tester
            .widget<Text>(find.byKey(const ValueKey('composer-speech-error')))
            .data!;
        final l = labels(true);
        expect(drawn, line(l), reason: 'cause "$name" read "$drawn"');
        // A sentence in his language, not the English stand-in and not the
        // generic line every cause used to share.
        expect(RegExp(r'[\u0600-\u06FF]').hasMatch(drawn), isTrue,
            reason: 'cause "$name" read "$drawn"');
        expect(drawn, isNot(l.speechFailed));
      });
    }

    testWidgets('a code with no family keeps the recognizer number, never "unknown"',
        (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester, dir: TextDirection.rtl, labelsOverride: labels(true));
      await tester.pump();
      final mic = find.byKey(const ValueKey('composer-mic'));
      final l = labels(true);
      String drawn() => tester
          .widget<Text>(find.byKey(const ValueKey('composer-speech-error')))
          .data!;

      // UNKNOWN carries the recognizer's integer in its message; that number is
      // the evidence, so it is what the line shows.
      await tester.tap(mic);
      await tester.pump();
      f.ctrl.add(const SpeechFailure('UNKNOWN', 'recognizer error 8'));
      await tester.pump();
      expect(drawn(), l.speechFailedCode('8'));

      // A code with no number and no family still says which code it was.
      await tester.tap(mic);
      await tester.pump();
      f.ctrl.add(const SpeechFailure('CLIENT', 'client error'));
      await tester.pump();
      expect(drawn(), l.speechFailedCode('CLIENT'));
      expect(drawn().toLowerCase(), isNot(contains('unknown')));
    });

    testWidgets('send cancels the recognizer before the text goes out', (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester);
      await tester.pump();
      await tester.tap(find.byKey(const ValueKey('composer-mic')));
      await tester.pump();
      f.ctrl.add(const SpeechPartial('ابعت'));
      await tester.pump();
      await tester.tap(btn('Send'));
      await tester.pump();
      await tester.pump();
      expect(f.calls, contains('cancel'));
      expect(h.port.sent.single.text, 'ابعت');
      // Nothing is left listening, so a late partial cannot touch the draft.
      f.ctrl.add(const SpeechPartial('متأخر'));
      await tester.pump();
      expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, '');
    });

    testWidgets('an unmapped failure shows the native message, a mapped one says what to do',
        (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester);
      await tester.pump();
      final mic = find.byKey(const ValueKey('composer-mic'));
      String line() => tester
          .widget<Text>(find.byKey(const ValueKey('composer-speech-error')))
          .data!;
      await tester.tap(mic);
      await tester.pump();
      f.ctrl.add(const SpeechFailure('UNKNOWN', 'recognizer error 99'));
      await tester.pump();
      // The recognizer's own number is what makes the next report diagnosable,
      // so it is what the line carries. The bridge's English message is not
      // printed: the line is the app's sentence in the app's language, and an
      // English fragment inside an Arabic composer was half the defect.
      expect(line(), contains('99'));
      expect(line(), isNot(contains('recognizer error')));
      expect(line().toLowerCase(), isNot(contains('unknown')));
      await tester.tap(mic);
      await tester.pump();
      f.ctrl.add(const SpeechFailure('LANGUAGE_UNAVAILABLE', 'language pack not installed'));
      await tester.pump();
      expect(line(), contains('speech pack'));
    });

    testWidgets('a failure puts the draft back and shows one line', (tester) async {
      final f = _FakeSpeech();
      final h = H(speech: f);
      await h.mount(tester);
      await tester.enterText(find.byType(TextField), 'قبل');
      await tester.pump();
      await tester.tap(find.byKey(const ValueKey('composer-mic')));
      await tester.pump();
      f.ctrl.add(const SpeechPartial(' وبعد'));
      await tester.pump();
      expect(
          tester.widget<TextField>(find.byType(TextField)).controller!.text,
          'قبل وبعد');
      f.ctrl.add(const SpeechFailure('NO_MATCH'));
      await tester.pump();
      expect(tester.widget<TextField>(find.byType(TextField)).controller!.text, 'قبل');
      expect(find.byKey(const ValueKey('composer-speech-error')), findsOneWidget);
    });
  });

  testWidgets('a session that moves under a draft pick wins the next send',
      (tester) async {
    // The model sheet commits on the session and writes no draft; the send
    // reads the draft first (flow.dart, _effectiveSelection). A pick left in
    // the draft would win the next send and silently undo the sheet's commit.
    final h = H(snap: snapshotWith(settings: sessionSettings('zai', 'glm')));
    await h.mount(tester);
    await tester.tap(find.text('GLM-4.6'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('OpenAI'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('GPT-5'));
    await tester.pumpAndSettle();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection!['modelId'],
        'g5');
    // The composer's own commit lands on the session: the draft already holds
    // it, so nothing is rewritten.
    void frame(int seq, String providerId, String modelId) =>
        h.t.onFrame!.call('sub1', ConversationFrame.snapshot(
            ConversationSnapshot(seq: seq, rest: {
              'control': {'canStop': false},
              'inputRouting': {'mode': 'startNow'},
              'settings': sessionSettings(providerId, modelId),
            }, queueItems: const []),
            toSeq: seq));
    frame(2, 'oa', 'g5');
    h.clock.flushFrames();
    await tester.pumpAndSettle();
    expect(h.c.read(composerDraftProvider(scope)).modelSelection!['modelId'],
        'g5');
    // The sheet commits GLM-4.6 on the session: a new snapshot, no draft write.
    frame(3, 'zai', 'glm');
    h.clock.flushFrames();
    await tester.pumpAndSettle();
    final held = h.c.read(composerDraftProvider(scope)).modelSelection!;
    expect((held['providerId'], held['modelId']), ('zai', 'glm'));
    expect(find.text('GLM-4.6'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'go');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent.single.modelSelection!['modelId'], 'glm');
  });

  testWidgets('Send over a real file chip refuses /compact: the count the view computes is the count the gate reads',
      (tester) async {
    final h = H();
    h.port.files = const [FileHit('/w/lib/main.dart')];
    await h.mount(tester);
    // The command first, the chip after: no chips exist yet, so replacing the
    // text cannot drop one.
    await tester.enterText(find.byType(TextField), '/compact @ma');
    await tester.pump(const Duration(milliseconds: 200));
    await tester.pump();
    expect(find.text('main.dart'), findsOneWidget);
    await tester.tap(find.text('main.dart'));
    await tester.pump();
    final ctl =
        tester.widget<TextField>(find.byType(TextField)).controller! as ReevComposerController;
    expect(ctl.chips.single.kind, ReevChipKind.file,
        reason: 'the chip has to be real, or the count proves nothing');
    // A keystroke after the pick: the suggestion menu closes on its own
    // trigger, and a tap while it is still up lands on the overlay.
    await tester.enterText(find.byType(TextField), '${ctl.text}please');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    expect(h.port.sent, isEmpty,
        reason: 'a /compact over a file chip must not reach the transport');
    expect(h.actions.single['type'], 'commandResponse');
    expect(h.actions.single['text'], contains('a context attachment'),
        reason: 'the refusal names what is in the way');
    expect(ctl.chips.single.kind, ReevChipKind.file);
    expect(ctl.plainText, contains('/compact'),
        reason: 'the draft stays: nothing failed, the send did not happen');
  });

  test('contextChipCount counts context and not the command chip', () {
    final c = ReevComposerController();
    c.insertChip(const ReevComposerChip(
        kind: ReevChipKind.file, label: 'a.png', id: '/w/a.png'));
    c.insertChip(const ReevComposerChip(
        kind: ReevChipKind.command, label: 'compact'));
    c.insertChip(const ReevComposerChip(
        kind: ReevChipKind.skill, label: 'pdf', id: '/s/pdf/SKILL.md'));
    expect(contextChipCount(c), 2,
        reason: 'the command chip is the command, not context');
  });

  testWidgets('an attached photo shows the picture, not a file icon, when the port has the bytes',
      (tester) async {
    // A real 1x1 PNG: the chip must paint the picked bytes, not a placeholder.
    const png1x1 =
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';
    final p = PreviewPort()..preview = MemoryImage(base64Decode(png1x1));
    final h = H(portOverride: p);
    await h.mount(tester);
    await h.c
        .read(composerFlowProvider(key).notifier)
        .addAttachment('a1', 'shot.png');
    await tester.pump();
    await tester.pump();
    final painted = tester
        .widgetList<Container>(find.byType(Container))
        .map((c) => c.decoration)
        .whereType<BoxDecoration>()
        .where((d) => d.image != null);
    expect(painted, isNotEmpty,
        reason: 'the chip thumbnail paints the picked bytes');
    expect(find.byIcon(Icons.image_outlined), findsNothing,
        reason: 'the generic image icon is only the no-bytes fallback');
  });
  testWidgets('a mount with no l10n delegates draws the key, not English prose',
      (t) async {
    // The app always installs the delegates (app/lib/app.dart:108,
    // launch.dart:192, bootstrap.dart:350), so this state is a bare harness or
    // an embedding. It used to draw English prose into whatever direction the
    // host had, which in an Arabic UI reads as a translation nobody did; a key
    // on screen reads as a broken harness, which is what it is.
    final h = H();
    await h.mount(t, delegates: const []);
    await t.tap(find.byIcon(Icons.add).first);
    await t.pump();
    await t.pump();
    expect(find.text('Add context'), findsNothing,
        reason: 'the composer drew its English fallback');
    expect(find.text('Type to search plugins, files, and chats'), findsNothing,
        reason: 'the composer drew its English fallback');
    expect(find.text('chatComposerContextShortcut'), findsOneWidget,
        reason: 'with no catalog the composer names the key it wanted');
    expect(find.text('chatComposerContextSearchHint'), findsOneWidget,
        reason: 'with no catalog the composer names the key it wanted');
  });

  testWidgets('Send carries the session highspeed execution to the port', (tester) async {
    // The last link: the host hands the view a controller, the view hands it to
    // submit, and the request that reaches the port carries the card's
    // selection and execution. Without this the draw never happens in the app.
    final api = _HsApi();
    final h = H(
        highspeed: HighspeedCardController(api: api),
        snap: snapshotWith(settings: _levelledSettings()));
    await h.mount(tester);
    await tester.enterText(find.byType(TextField), 'accelerate me');
    await tester.pump();
    await tester.tap(btn('Send'));
    await tester.pump();
    await tester.pump();
    final r = h.port.sent.single;
    expect(r.text, 'accelerate me');
    expect(r.modelExecution, {
      'selectionScope': 'execution',
      'requestAuth': {'scheme': 'card', 'token': 't0k'},
      'selectionFallback': {'mode': 'session'},
    });
    expect(r.modelSelection,
        {'providerId': 'account:zai-highspeed-card', 'modelId': 'glm-x'});
    expect(api.prepares.single, {
      'providerId': 'zai',
      'model': 'glm',
      'reasoningLevel': 'high',
    });
  });
}
