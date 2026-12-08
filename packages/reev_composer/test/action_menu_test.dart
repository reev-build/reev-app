import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';
import 'view_test.dart' show catalog, labels;

/// Original ChatPromptActionMenu: "+" opens the ADD menu (Attachments /
/// Goal / Workflow + plugin and file previews) instead of the raw picker.
const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');

class H {
  H({String? session = 's1', MentionCatalog mentions = const MentionCatalog()}) {
    key = ComposerKey(ws, scope, session);
    c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(t),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(catalog),
      mentionCatalogProvider.overrideWithValue(mentions),
    ]);
  }
  late final ComposerKey key;
  final t = FakeTransport();
  final port = FakePort();
  final clock = FakeClock();
  late final ProviderContainer c;
  var attachTaps = 0;

  Future<void> mount(WidgetTester tester, {bool ar = false, double scale = 1.0}) async {
    tester.view.physicalSize = const Size(390 * 2, 700 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        locale: Locale(ar ? 'ar' : 'en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        builder: (context, child) => MediaQuery(
          data: MediaQuery.of(context).copyWith(
              disableAnimations: true, textScaler: TextScaler.linear(scale)),
          child: child!,
        ),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposerView(
                composerKey: key,
                labels: labels(ar),
                onAttach: () => attachTaps++,
              ),
            ),
          ),
        ),
      ),
    ));
    await tester.pump();
    await tester.pump();
    t.onFrame?.call('sub1', ConversationFrame.snapshot(snapshotWith(), toSeq: 1));
    await tester.pump();
    clock.flushFrames();
    await tester.pump();
  }
}

void main() {
  testWidgets('+ opens the ADD menu; Goal hidden for a live session',
      (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Add'), findsOneWidget);
    expect(find.text('Attachments'), findsOneWidget);
    expect(find.text('Goal'), findsNothing);
    expect(find.text('Plugins'), findsOneWidget);
    expect(find.text('Files'), findsOneWidget);
    expect(h.attachTaps, 0, reason: 'the + opens the menu, not the picker');
  });

  testWidgets('Attachments row calls onAttach and closes the menu',
      (tester) async {
    final h = H();
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    await tester.tap(find.text('Attachments'));
    await tester.pump();
    expect(h.attachTaps, 1);
    expect(find.text('Add'), findsNothing);
  });

  testWidgets('draft session: Goal row inserts a /goal chip', (tester) async {
    final h = H(session: null);
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Goal'), findsOneWidget);
    await tester.tap(find.text('Goal'));
    await tester.pump();
    expect(find.text('Add'), findsNothing, reason: 'menu closed on select');
    // The command chip renders its label inside the composer.
    expect(find.text('goal'), findsOneWidget);
  });

  testWidgets('no Workflow row when the catalog lacks the command',
      (tester) async {
    final h = H(session: null);
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Workflow'), findsNothing);
  });

  testWidgets('Workflow row when the catalog carries the command',
      (tester) async {
    final h = H(session: null);
    await h.mount(tester);
    h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
      {'name': 'workflow', 'description': 'Run a workflow'},
    ]);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Workflow'), findsOneWidget);
  });

  testWidgets('no overflow at 2.0x text, ar', (tester) async {
    final h = H(
        session: null,
        mentions: const MentionCatalog(plugins: [
          MentionEntry('p1', 'web-search', description: 'Search the web')
        ]));
    h.port.files = [FileHit('/w/lib/main.dart')];
    await h.mount(tester, ar: true, scale: 2.0);
    await tester.tap(find.bySemanticsLabel('إرفاق'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump();
    expect(find.text('الهدف'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  for (final ar in [false, true]) {
    testWidgets('golden: ADD menu open, ${ar ? 'ar' : 'en'}', (tester) async {
      final h = H(
          session: null,
          mentions: const MentionCatalog(plugins: [
            MentionEntry('p1', 'web-search', description: 'Search the web')
          ]));
      h.port.files = [FileHit('/w/lib/main.dart'), FileHit('/w/README.md')];
      await h.mount(tester, ar: ar);
      h.c.read(workspaceConfigProvider(ws).notifier).setSlashCommands([
        {'name': 'workflow', 'description': 'Run a workflow'},
      ]);
      await tester.tap(find.bySemanticsLabel(ar ? 'إرفاق' : 'Attach'));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pump();
      expect(find.text(ar ? 'الهدف' : 'Goal'), findsOneWidget);
      await expectLater(find.byType(Overlay).first,
          matchesGoldenFile('goldens/action_menu_${ar ? 'ar' : 'en'}.png'));
    });
  }

  testWidgets('plugin and file previews insert chips', (tester) async {
    final h = H(
        mentions: const MentionCatalog(
            plugins: [MentionEntry('p1', 'web-search', description: 'Search the web')]));
    h.port.files = [FileHit('/w/lib/main.dart'), FileHit('/w/README.md')];
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('web-search'), findsOneWidget);
    // Files arrive asynchronously (debounced search).
    expect(find.text('main.dart'), findsNothing);
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump();
    expect(find.text('main.dart'), findsOneWidget);
    await tester.tap(find.text('main.dart'));
    await tester.pump();
    expect(find.text('Add'), findsNothing);
    // The file chip renders in the composer.
    expect(find.text('main.dart'), findsOneWidget);
  });

  testWidgets('the ADD menu lists sessions, and picking one inserts its chip',
      (tester) async {
    // Row 43: the reference's add menu carries the sessions group alongside
    // files (ChatPromptActionMenu.tsx:100-108, 183-195 @82a618d4).
    final h = H(
        mentions: const MentionCatalog(sessions: [
      MentionEntry('s-9', 'Quarterly plan'),
    ]));
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Sessions'), findsOneWidget);
    await tester.scrollUntilVisible(find.text('Quarterly plan'), 60,
        scrollable: find.byType(Scrollable).last);
    await tester.pump();
    expect(find.text('Quarterly plan'), findsOneWidget);
    await tester.tap(find.text('Quarterly plan'));
    await tester.pump();
    expect(find.text('Add'), findsNothing, reason: 'menu closed on select');
  });

  testWidgets('no sessions group at all when the list is empty', (tester) async {
    // buildVisibleMentionGroups drops a context group with no items unless it
    // is loading or carrying an error (mentionSearch.ts:44-54 @82a618d4), so
    // an empty sessions list is not a heading with empty text: it is absent.
    final h = H();
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Sessions'), findsNothing);
    expect(find.text('Files'), findsOneWidget, reason: 'the other groups stand');
  });
}
