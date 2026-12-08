// These scenes render the pane's DEFAULT row, packages/reev_session_pane/lib/
// src/widgets/row_view.dart, built from timeline.dart's own itemBuilder. That
// widget has no production call site: the app's only mount of SessionPane
// (app/lib/screens/session_screen.dart:1609) passes a rowBuilder at :1619 and
// draws the app's own row (ReevConversationRowView) instead.
//
// So these 57 goldens are coverage of the pane's default row, and they are NOT
// proof of what the shipped transcript looks like. 26 of the 29 test files that
// mount SessionPane mount it without a rowBuilder, so most of this package's
// green is about the same widget.
//
// Do not quote these scenes as "the pane looks right". The shipped path is
// covered by app/test/session_transcript_golden_test.dart, which mounts the app.
//
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart'
    show ReevConversationRowView, ReevRowClock;

SessionPaneState _long(SessionPaneState base, String line, String user) {
  // Real transcript (part 4 recipe) + the fixture's tasks.
  final rtl = base.title.codeUnitAt(0) > 0x600;
  final tr = transcriptFixture(rtl: rtl);
  return SessionPaneState(
      title: tr.title,
      tasks: base.tasks,
      rows: tr.rows,
      mode: base.mode,
      modelLabel: tr.modelLabel,
      contextUsage: tr.contextUsage);
}

/// The instant every master is cut against, built from literals so it can never
/// drift with the calendar. The row draws its reply time from this clock, so the
/// label is the time alone in every locale and no date reaches a pixel.
final _pin = DateTime(2026, 1, 1, 21, 33);

/// The row the app draws, from the pane row the fixture supplies.
///
/// The app never sets the pane row's own `timeLabel`; it renders the reply
/// through reev_timeline_rows, which shapes the time from the row's `createdAt`
/// against ReevRowClock (message_rows.dart:430). A master drawn from the pane's
/// default row therefore shows a label production cannot produce, and the reply
/// time the app really draws had no golden at all. Kinds this does not map keep
/// the pane's own row, so each master that moves here moves for the reply time
/// and nothing else.
Map<String, Object?>? _rawRow(ConversationRow row) => switch (row) {
      AssistantTextRow r => {
          'rowId': r.id,
          'kind': 'assistantText',
          'text': r.markdown,
          'state': r.state == AssistantTextState.streaming
              ? 'streaming'
              : 'complete',
          'createdAt': _pin.millisecondsSinceEpoch,
        },
      _ => null,
    };

Widget app(SessionPaneState s, Locale l, Brightness b) => ReevRowClock(
      now: () => _pin,
      child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: l,
      theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: SessionPane(
        controller: FixtureController(s),
        markdownBuilder: fixtureMarkdown,
        rowBuilder: (ctx, row, def) {
          final raw = _rawRow(row);
          return raw == null
              ? null
              : ReevConversationRowView(
                  row: raw,
                  assistantTextBuilder: fixtureMarkdown);
        },
        host: SessionPaneHost(
            onToggleSidebar: () {}, onNewTask: () {}, onToggleTerminal: () {}, onToggleSidePane: () {}),
      ),
      ),
    );

void main() {

  // Phone viewports 6.4-7in only (user rule): 390x844, 412x915, 430x932.
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(WidgetTester t, Size sz, SessionPaneState s, Locale l, Brightness b, String name,
      {bool expandTasks = false, Future<void> Function(WidgetTester)? after}) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(key: const Key('shot'), child: app(s, l, b)));
    await t.pump(const Duration(milliseconds: 200));
    if (expandTasks) {
      await t.tap(find.byKey(const Key('tasks-toggle')));
      await t.pump(const Duration(milliseconds: 300));
      await t.pump(const Duration(milliseconds: 1500)); // let the ink ripple finish
    }
    if (after != null) {
      await after(t);
      await t.pump(const Duration(milliseconds: 400));
    }
    await t.pump(const Duration(milliseconds: 100));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  const enLine = 'The refresh token is never persisted, so every cold start logs the user out.';
  const enUser = 'Why does login fail on Android?';
  const arLine = 'رمز التحديث لا يتم حفظه أبدا، لذلك يخرج المستخدم عند كل تشغيل.';
  const arUser = 'لماذا يفشل تسجيل الدخول على أندرويد؟';

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('EN LTR light $tag', (t) async {
      await shot(t, sz, _long(englishFixture(), enLine, enUser), const Locale('en'),
          Brightness.light, 'pane_en_light');
    });
    testWidgets('EN LTR dark $tag', (t) async {
      await shot(t, sz, _long(englishFixture(), enLine, enUser), const Locale('en'),
          Brightness.dark, 'pane_en_dark');
    });
    testWidgets('EN dark permission dock $tag', (t) async {
      final s = _long(englishFixture(), enLine, enUser);
      await shot(
          t,
          sz,
          SessionPaneState(
              title: s.title, rows: s.rows, modelLabel: s.modelLabel, permission: fixturePermission),
          const Locale('en'),
          Brightness.dark,
          'pane_en_dark_permission');
    });
    testWidgets('AR RTL dark permission dock $tag', (t) async {
      final s = _long(arabicFixture(), arLine, arUser);
      await shot(
          t,
          sz,
          SessionPaneState(
              title: s.title, rows: s.rows, modelLabel: s.modelLabel, permission: fixturePermission),
          const Locale('ar'),
          Brightness.dark,
          'pane_ar_rtl_dark_permission');
    });
    testWidgets('AR RTL dark permission dock, Arabic wire options $tag',
        (t) async {
      final s = _long(arabicFixture(), arLine, arUser);
      await shot(
          t,
          sz,
          SessionPaneState(
              title: s.title,
              rows: s.rows,
              modelLabel: s.modelLabel,
              permission: fixturePermissionWireAr),
          const Locale('ar'),
          Brightness.dark,
          'pane_ar_rtl_dark_permission_wire_ar');
    });
    for (final dark in [true, false]) {
      testWidgets('EN question ${dark ? 'dark' : 'light'} $tag', (t) async {
        final s = _long(englishFixture(), enLine, enUser);
        await shot(t, sz, SessionPaneState(title: s.title, rows: s.rows, modelLabel: s.modelLabel, question: fixtureQuestionEn),
            const Locale('en'), dark ? Brightness.dark : Brightness.light, 'pane_en_${dark ? 'dark' : 'light'}_question');
      });
      testWidgets('AR question ${dark ? 'dark' : 'light'} $tag', (t) async {
        final s = _long(arabicFixture(), arLine, arUser);
        await shot(t, sz, SessionPaneState(title: s.title, rows: s.rows, modelLabel: s.modelLabel, question: fixtureQuestionAr),
            const Locale('ar'), dark ? Brightness.dark : Brightness.light, 'pane_ar_rtl_${dark ? 'dark' : 'light'}_question');
      });
    }
    for (final ar in [false, true]) {
      final loc = ar ? 'ar_rtl' : 'en';
      testWidgets('${ar.toString()} question multi step $tag', (t) async {
        final s = _long(ar ? arabicFixture() : englishFixture(), enLine, enUser);
        await shot(t, sz,
            SessionPaneState(title: s.title, rows: s.rows, modelLabel: s.modelLabel, question: ar ? fixtureQuestionAr : fixtureQuestionEn),
            Locale(ar ? 'ar' : 'en'), Brightness.dark, 'pane_${loc}_dark_question_multi', after: (t) async {
          await t.tap(find.text(ar ? 'OAuth مع رموز التحديث' : 'OAuth with refresh tokens'));
          await t.pump();
          await t.tap(find.text(ar ? 'التالي' : 'Next'));
          await t.pump(const Duration(milliseconds: 400));
          await t.tap(find.text(ar ? 'أندرويد' : 'Android'));
          await t.tap(find.text(ar ? 'أخرى...' : 'Other...'));
          await t.pump(const Duration(milliseconds: 400));
          await t.enterText(find.byType(TextField), ar ? 'ساعة ذكية' : 'Smart watch');
          await t.pump();
        });
      });
    }
    for (final ar in [false, true]) {
      testWidgets('${ar.toString()} simple permission $tag', (t) async {
        final s = _long(ar ? arabicFixture() : englishFixture(), enLine, enUser);
        await shot(t, sz,
            SessionPaneState(title: s.title, rows: s.rows, modelLabel: s.modelLabel, permission: fixturePermissionSimple),
            Locale(ar ? 'ar' : 'en'), Brightness.dark, 'pane_${ar ? 'ar_rtl' : 'en'}_dark_permission_simple');
      });
    }
    for (final ar in [false, true]) {
      testWidgets('${ar.toString()} reply states $tag', (t) async {
        t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
        t.view.devicePixelRatio = 2.75;
        addTearDown(t.view.reset);
        await t.pumpWidget(RepaintBoundary(key: const Key('shot'), child: app(statesFixture(rtl: ar), Locale(ar ? 'ar' : 'en'), Brightness.dark)));
        await t.pump(const Duration(milliseconds: 300));
        await expectLater(find.byKey(const Key('shot')),
            matchesGoldenFile('goldens/pane_${ar ? 'ar_rtl' : 'en'}_dark_states_${sz.width.toInt()}x${sz.height.toInt()}.png'));
      });
    }
    testWidgets('AR RTL light $tag', (t) async {
      await shot(t, sz, _long(arabicFixture(), arLine, arUser), const Locale('ar'),
          Brightness.light, 'pane_ar_rtl_light');
    });
    testWidgets('AR RTL dark, tasks expanded $tag', (t) async {
      await shot(t, sz, _long(arabicFixture(), arLine, arUser), const Locale('ar'),
          Brightness.dark, 'pane_ar_rtl_dark_tasks', expandTasks: true);
    });
  }

  // Workspace-hook soft-gate banner (original D4): 390 only, en + ar dark.
  SessionPaneState hookState(SessionPaneState base) => SessionPaneState(
      title: base.title,
      rows: base.rows,
      modelLabel: base.modelLabel,
      hookAdmission: const SessionHookAdmission(
          pendingCount: 3, bundleDigest: 'dg-1', workspaceIdentity: 'ws-1'));
  testWidgets('EN dark workspace-hook banner 390x844', (t) async {
    await shot(t, const Size(390, 844), hookState(_long(englishFixture(), enLine, enUser)),
        const Locale('en'), Brightness.dark, 'pane_en_dark_hook_banner');
  });
  testWidgets('AR RTL dark workspace-hook banner 390x844', (t) async {
    await shot(t, const Size(390, 844), hookState(_long(arabicFixture(), arLine, arUser)),
        const Locale('ar'), Brightness.dark, 'pane_ar_rtl_dark_hook_banner');
  });

  // Access-mode dropdown (user ruling 7:34, reference mode-menu shot):
  // compact anchored popup, en + ar, 390 dark.
  for (final (l, name) in [(const Locale('en'), 'en'), (const Locale('ar'), 'ar')]) {
    testWidgets('$name access-mode dropdown 390x844', (t) async {
      t.view.physicalSize = const Size(390 * 2.75, 844 * 2.75);
      t.view.devicePixelRatio = 2.75;
      addTearDown(t.view.reset);
      await t.pumpWidget(RepaintBoundary(
          key: const Key('shot'),
          child: app(_long(l.languageCode == 'ar' ? arabicFixture() : englishFixture(),
              l.languageCode == 'ar' ? arLine : enLine,
              l.languageCode == 'ar' ? arUser : enUser), l, Brightness.dark)));
      await t.pump(const Duration(milliseconds: 200));
      await t.tap(find.byKey(const Key('mode-chip')));
      await t.pump(const Duration(milliseconds: 300));
      await t.pump(const Duration(milliseconds: 500));
      await expectLater(find.byKey(const Key('shot')),
          matchesGoldenFile('goldens/pane_${name}_dark_mode_dropdown_390x844.png'));
    });
  }

  // The fixture's own prose in Arabic, on the row that started a hunt for a
  // defect the app does not have: production builds this divider from the
  // catalog (reev_timeline_rows' chat.modelChange keys), so a fixture cut for
  // an Arabic frame has to carry the Arabic label or the frame lies.
  testWidgets('AR RTL dark model-change divider 390x844', (t) async {
    await shot(t, const Size(390, 844), arabicFixture(), const Locale('ar'),
        Brightness.dark, 'pane_ar_rtl_dark_marker');
  });

  testWidgets('the Arabic fixture draws its divider in Arabic', (t) async {
    await t.pumpWidget(app(arabicFixture(), const Locale('ar'), Brightness.dark));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('استخدام GLM 4.6'), findsOneWidget);
    expect(find.text('Using GLM 4.6'), findsNothing);
  });
}
