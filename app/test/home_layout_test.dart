import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';

/// WS transport that records commands and accepts them, never connecting.
class RecordingWsTransport extends ReevWsConversationTransport {
  RecordingWsTransport()
      : super(ReevWsClient(
          ReevWsConfig(
              uri: Uri.parse('wss://example.invalid/ws'),
              token: 't',
              clientId: 'c'),
          connector: (uri, headers) =>
              throw StateError('offline test transport'),
        ));
  final sent = <(String, String?, Map<String, dynamic>)>[];
  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async {
    sent.add((type, sessionId, payload));
    return CommandAckResult(commandId ?? 'cmd-1', 'accepted', 1);
  }
}

ReevComposerCommands cmds(ReevWsConversationTransport tr) =>
    ReevComposerCommands(tr,
        attachments: (id) => throw StateError('no attachments in test'));


void main() {
  setUpAll(loadReevTestFonts);
  for (final loc in ['en', 'ar']) {
    testWidgets('empty-chat home: composer at the bottom, greeting above, $loc',
        (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final tr = RecordingWsTransport();
      var manage = 0;
      await t.pumpWidget(ProviderScope(
        overrides: [
          localeProvider.overrideWith((_) => Locale(loc)),
          activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
          composerCommandsProvider.overrideWithValue(cmds(tr)),
          composerPortProvider.overrideWithValue(FakePort()),
          conversationTransportProvider.overrideWithValue(tr),
          activeComposerBaseProvider.overrideWith((_) => (
                workspace: const WorkspaceKey('/w'),
                scope: const ComposerScope('mobile', 'host', null),
              )),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: Locale(loc),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Scaffold(
            body: RepaintBoundary(
              key: const Key('shot'),
              child: HomeScreen(
                composerKey: const ComposerKey(
                    WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
                onManageModels: () => manage++,
                // Production wires the idle chip to Routes.automations; the
                // golden must show all four chips.
                onOpenAutomations: () {},
                // Pinned so the golden does not depend on the wall clock.
                greetingClock: () => DateTime(2026, 1, 1, 15),
              ),
            ),
          ),
        ),
      ));
      for (var i = 0; i < 6; i++) {
        await t.pump(const Duration(milliseconds: 100));
      }
      final composer = t.getRect(find.byType(ReevComposerView));
      final greeting = t.getRect(find.byKey(const ValueKey('home.greeting')));
      // Old-app spec: the card sits in the upper two thirds, 52.7pt under the
      // greeting band (not pinned to the bottom).
      final specTop =
          kHomeGreetingTop + kHomeGreetingHeight + kHomeGreetingToCard;
      expect(composer.top, greaterThanOrEqualTo(specTop - 1));
      // Greeting is always one line, so the card sits at the spec top.
      expect(composer.top, lessThan(specTop + 3));
      expect(composer.bottom, lessThan(844 * 0.75));
      expect(greeting.bottom, lessThan(composer.top));
      expect(t.takeException(), isNull);
      await expectLater(find.byKey(const Key('shot')),
          matchesGoldenFile('goldens/home_empty_$loc.png'));
      // Picker is never missing: with no providers the Manage models entry shows.
      await t.tap(find.byKey(const ValueKey('composer.manageModels')));
      expect(manage, 1);
    });
  }

  // Original ConversationDraftEmptyState boundaries: 5/9/12/14/18/23.
  for (final (hour, expected) in [
    (7, 'Morning, ready when you are'),
    (10, 'Morning, how can I help?'),
    (13, 'Noon break?'),
    (15, 'Good afternoon! Leave the rest to me.'),
    (20, 'Evening, nice work today'),
    (1, "It's late—remember to take care of yourself."),
  ]) {
    testWidgets('greeting at ${hour}h', (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final tr = RecordingWsTransport();
      await t.pumpWidget(ProviderScope(
        overrides: [
          localeProvider.overrideWith((_) => const Locale('en')),
          activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
          composerCommandsProvider.overrideWithValue(cmds(tr)),
          composerPortProvider.overrideWithValue(FakePort()),
          conversationTransportProvider.overrideWithValue(tr),
          activeComposerBaseProvider.overrideWith((_) => (
                workspace: const WorkspaceKey('/w'),
                scope: const ComposerScope('mobile', 'host', null),
              )),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: const Locale('en'),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Scaffold(
            body: HomeScreen(
              composerKey: const ComposerKey(
                  WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
              greetingClock: () => DateTime(2026, 1, 1, hour),
            ),
          ),
        ),
      ));
      for (var i = 0; i < 6; i++) {
        await t.pump(const Duration(milliseconds: 100));
      }
      expect(find.text(expected), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }

  // The band at 15h, read from the Arabic catalog instead of the English
  // literal above: this is the string an Arabic build actually draws.
  testWidgets('greeting at 15h draws the Arabic catalog string', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final tr = RecordingWsTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('ar')),
        activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
        composerCommandsProvider.overrideWithValue(cmds(tr)),
        composerPortProvider.overrideWithValue(FakePort()),
        conversationTransportProvider.overrideWithValue(tr),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('ar'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Scaffold(
          body: HomeScreen(
            composerKey: const ComposerKey(
                WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
            greetingClock: () => DateTime(2026, 1, 1, 15),
          ),
        ),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final r = lookupReevL10n(const Locale('ar'));
    final drawn = t.widget<Text>(find.byKey(const ValueKey('home.greeting'))).data;
    expect(drawn, r.chatEmptyGreetingAfternoon,
        reason: 'the 14-18 band must draw the Arabic catalog string');
    expect(drawn, isNot('Good afternoon! Leave the rest to me.'),
        reason: 'the English literal reached the Arabic build');
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(drawn!), isTrue,
        reason: 'the greeting drew no Arabic at all');
    expect(t.takeException(), isNull);
  });

  testWidgets('no overflow at 2.0x text, ar', (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final tr = RecordingWsTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('ar')),
        activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
        composerCommandsProvider.overrideWithValue(cmds(tr)),
        composerPortProvider.overrideWithValue(FakePort()),
        conversationTransportProvider.overrideWithValue(tr),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('ar'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context)
              .copyWith(textScaler: const TextScaler.linear(2.0)),
          child: child!,
        ),
        home: Scaffold(
          body: HomeScreen(
            composerKey: const ComposerKey(
                WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
            greetingClock: () => DateTime(2026, 1, 1, 15),
            onOpenAutomations: () {},
          ),
        ),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(find.byKey(const ValueKey('home.suggestions')), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
