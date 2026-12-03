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

import 'home_layout_test.dart' show RecordingWsTransport, cmds;
import 'support.dart';

/// Original ConversationDraftSuggestedPrompts: chips 1-3 replace the draft
/// text through the composer insert bus; the idle chip opens automations.
void main() {
  setUpAll(loadReevTestFonts);

  Future<(ProviderContainer, List<ComposerInsert>)> pumpHome(
    WidgetTester t, {
    required Locale locale,
    VoidCallback? onOpenAutomations,
  }) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final tr = RecordingWsTransport();
    final container = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => locale),
      activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
      composerCommandsProvider.overrideWithValue(cmds(tr)),
      composerPortProvider.overrideWithValue(FakePort()),
      conversationTransportProvider.overrideWithValue(tr),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('mobile', 'host', null),
          )),
    ]);
    addTearDown(container.dispose);
    final inserts = <ComposerInsert>[];
    final sub = container.read(composerCommandBusProvider).inserts.listen(
          inserts.add,
        );
    addTearDown(sub.cancel);
    await t.pumpWidget(UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: locale,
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
            onOpenAutomations: onOpenAutomations,
          ),
        ),
      ),
    ));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    return (container, inserts);
  }

  testWidgets('en chips render; prompt chips insert, idle chip opens automations',
      (t) async {
    var opened = 0;
    final (_, inserts) = await pumpHome(t,
        locale: const Locale('en'), onOpenAutomations: () => opened++);
    expect(find.text('Weekly Summary'), findsOneWidget);
    expect(find.text('Error Fix'), findsOneWidget);
    expect(find.text('PPT Creation'), findsOneWidget);
    expect(find.text('Idle-time task'), findsOneWidget);
    await t.tap(find.text('Weekly Summary'));
    await t.pump();
    expect(inserts, hasLength(1));
    expect(inserts.single.mode, 'replace');
    expect(inserts.single.text, contains('week\'s changes'));
    // The 4th chip overflows the 390px viewport: scroll it into view.
    await t.ensureVisible(find.text('Idle-time task'));
    await t.pump();
    await t.tap(find.text('Idle-time task'));
    await t.pump();
    expect(opened, 1);
    expect(inserts, hasLength(1), reason: 'idle chip navigates, no insert');
    expect(t.takeException(), isNull);
  });

  testWidgets('ar chips render and insert the Arabic prompt', (t) async {
    final (_, inserts) = await pumpHome(t,
        locale: const Locale('ar'), onOpenAutomations: () {});
    expect(find.text('ملخص الأسبوع'), findsOneWidget);
    expect(find.text('مهمة وقت الخمول'), findsOneWidget);
    await t.tap(find.text('ملخص الأسبوع'));
    await t.pump();
    expect(inserts, hasLength(1));
    expect(inserts.single.text, contains('هذا الأسبوع'));
    expect(t.takeException(), isNull);
  });

  testWidgets('no automations callback hides the idle chip', (t) async {
    await pumpHome(t, locale: const Locale('en'));
    expect(find.text('Weekly Summary'), findsOneWidget);
    expect(find.text('Idle-time task'), findsNothing);
    expect(t.takeException(), isNull);
  });
}
