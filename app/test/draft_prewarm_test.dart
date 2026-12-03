import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/shell/access_mode.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show AccessModeDropdown, AccessModeTrigger, ApprovalMode, PaneStrings;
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
  test('draft prewarm sends createSession with no firstInput, client id', () async {
    final tr = RecordingWsTransport();
    final c = ProviderContainer(overrides: [
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(cmds(tr)),
    ]);
    addTearDown(c.dispose);
    final sid = await c.read(draftSessionProvider.future);
    expect(sid, startsWith('draft-'));
    expect(tr.sent.single.$1, 'createSession');
    expect(tr.sent.single.$2, isNull, reason: 'envelope sessionId is null');
    expect(tr.sent.single.$3['workspaceId'], 'ws-1');
    expect(tr.sent.single.$3['sessionId'], sid);
    expect(tr.sent.single.$3.containsKey('firstInput'), isFalse);
  });

  test('draft prewarm is null with no workspace id or on command failure',
      () async {
    final c = ProviderContainer(overrides: [
      composerCommandsProvider.overrideWithValue(cmds(RecordingWsTransport())),
    ]);
    addTearDown(c.dispose);
    expect(await c.read(draftSessionProvider.future), isNull);

    final c2 = ProviderContainer(overrides: [
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(cmds(RecordingWsTransport())),
    ]);
    addTearDown(c2.dispose);
    // Unimplemented transport would throw; the provider swallows to null.
    final c3 = ProviderContainer(overrides: [
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
    ]);
    addTearDown(c3.dispose);
    expect(await c3.read(draftSessionProvider.future), isNull);
    expect(await c2.read(draftSessionProvider.future), isNotNull);
  });

  testWidgets('home composer is re-keyed with the prewarmed draft session',
      (t) async {
    final tr = RecordingWsTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('en')),
        activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
        composerCommandsProvider.overrideWithValue(cmds(tr)),
        composerPortProvider.overrideWithValue(FakePort()),
        conversationTransportProvider.overrideWithValue(FakeTransport()),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: MediaQuery(
        data: MediaQueryData(size: Size(390, 844)),
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: const Locale('en'),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: const Scaffold(body: _HeroProbe()),
        ),
      ),
    ));
    // Before the prewarm resolves the composer is a draft (null session).
    expect(t.widget<HomeScreen>(find.byType(HomeScreen)).composerKey.sessionId,
        isNull);
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final key =
        t.widget<HomeScreen>(find.byType(HomeScreen)).composerKey;
    expect(key.sessionId, startsWith('draft-'));
    expect(tr.sent.single.$1, 'createSession');
  });

  testWidgets('home access button opens the sheet and records the pick',
      (t) async {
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
      child: MediaQuery(
        data: MediaQueryData(size: Size(390, 844)),
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: const Locale('en'),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: const Scaffold(body: _HeroProbe()),
        ),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    await t.tap(find.byKey(const Key('access-mode')));
    await t.pump(const Duration(milliseconds: 300));
    await t.pump(const Duration(milliseconds: 500));
    // All five ruled modes are exposed, reference order.
    for (final label in [
      'Plan mode',
      'Ask before changes',
      'Autonomous mode',
      '2P Mode',
      'Full access'
    ]) {
      expect(find.text(label), findsOneWidget, reason: label);
    }
    await t.tap(find.byKey(const Key('access-option-plan')));
    await t.pump(const Duration(milliseconds: 300));
    await t.pump(const Duration(milliseconds: 500));
    final container = ProviderScope.containerOf(t.element(find.byType(Scaffold)));
    expect(container.read(draftAccessModeProvider), ApprovalMode.plan);
    // No snapshot revision on a fresh draft: nothing sent beyond the prewarm.
    expect(tr.sent.map((c) => c.$1), ['createSession']);
  });
}

class _HeroProbe extends ConsumerWidget {
  const _HeroProbe();
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider);
    final draftSid = ref.watch(draftSessionProvider).valueOrNull;
    return HomeScreen(
      composerKey: ComposerKey(base!.workspace, base.scope, draftSid),
      accessControl: AccessModeDropdown(
        key: const Key('access-mode'),
        current: ref.watch(draftAccessModeProvider),
        onSelected: (m) =>
            ref.read(draftAccessModeProvider.notifier).state = m,
        tooltip: PaneStrings.of(context).t('mode'),
        child: AccessModeTrigger(
            semanticLabel: PaneStrings.of(context).t('mode')),
      ),
    );
  }
}
