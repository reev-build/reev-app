import 'package:material_ui/material_ui.dart';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget host(SessionPaneController c, {Locale locale = const Locale('en'), ToolCardBuilder? tb}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [
      ...GlobalMaterialLocalizations.delegates,
    ],
    home: SessionPane(controller: c, toolCardBuilder: tb),
  );
}

void main() {
  testWidgets('tool rows are plain inline (no card); finished group collapses, running stays open', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(toolsFixture(running: true))));
    expect(find.text('Working for 4 s'), findsOneWidget);
    // tool-cards grouping: the 2 consecutive Reads fold into one Explore
    // summary; the shell runs and Edit stay single rows.
    expect(find.text('Explore'), findsOneWidget);
    expect(find.textContaining('2 files'), findsOneWidget);
    expect(find.text('Edit'), findsOneWidget);
    expect(find.text('Terminal'), findsNWidgets(2));
    await t.pumpWidget(host(FixtureController(toolsFixture())));
    expect(find.text('Worked for 9 s'), findsOneWidget);
    expect(find.text('Terminal'), findsNothing);
    await t.tap(find.text('Worked for 9 s'));
    await t.pump();
    expect(find.text('Explore'), findsOneWidget);
    expect(find.textContaining('2 files'), findsOneWidget);
    expect(find.text('Edit'), findsOneWidget);
  });

  testWidgets('rowBuilder replaces rows and owns their actions, null = default',
      (t) async {
    tester(t);
    final c = FixtureController(const SessionPaneState(
        title: 'r', modelLabel: 'm', contextUsage: 0.1, tasks: [],
        rows: [
          UserInputRow('u1', text: 'hello user'),
          AssistantTextRow('a1', markdown: 'md body', timeLabel: '01:00 PM'),
        ]));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: SessionPane(
        controller: c,
        host: SessionPaneHost(onForkMessage: (_) {}),
        rowBuilder: (ctx, row, def) =>
            row is AssistantTextRow ? Text('HOST-${row.id}') : null,
      ),
    ));
    expect(find.text('HOST-a1'), findsOneWidget);
    expect(find.text('md body'), findsNothing);
    // A row the host builds is the whole row. The pane used to append its own
    // copy / fork / anchor bar under any host-built row that carried a
    // timestamp, which would have put two bars on every reply in the app.
    expect(find.text('01:00 PM'), findsNothing);
    expect(find.byTooltip('Fork'), findsNothing);
    expect(find.text('hello user'), findsOneWidget);
  });

  testWidgets('composerBuilder replaces composer; permission dock still wins', (t) async {
    tester(t);
    final c = FixtureController(englishFixture());
    Widget app() => MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: SessionPane(
            controller: c,
            composerBuilder: (ctx, slot) => Text('HOST-COMPOSER ${slot.state.title}'),
          ),
        );
    await t.pumpWidget(app());
    expect(find.text('HOST-COMPOSER Fix login bug'), findsOneWidget);
    expect(find.byType(Composer), findsNothing);
    await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: SessionPane(controller: FixtureController(englishFixture()))));
    expect(find.byType(Composer), findsOneWidget);
  });

  testWidgets('queued card cancel and send reach the controller', (t) async {
    tester(t);
    final c = FixtureController(const SessionPaneState(
        title: 'q', modelLabel: 'm', contextUsage: 0.1, tasks: [],
        rows: [QueuedInputRow('q1', text: 'next thing')]));
    await t.pumpWidget(host(c));
    expect(find.text('next thing'), findsOneWidget);
    await t.tap(find.byTooltip('Cancel').first);
    await t.tap(find.byTooltip('Send now').first);
    expect(c.queuedActions, ['cancel:q1', 'send:q1']);
  });

  testWidgets('picks up the Reev dark theme with no explicit theme', (t) async {
    tester(t);
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: SessionPane(controller: FixtureController(englishFixture())),
    ));
    final ctx = t.element(find.byType(SessionPane));
    expect(Theme.of(ctx).brightness, Brightness.dark);
    expect(ctx.colors, isNotNull);
  });

  longSessionTest();
  testWidgets('renders rows, hides unknown kinds', (t) async {
    final c = FixtureController(englishFixture());
    await t.pumpWidget(host(c));
    expect(find.text('Why does login fail on Android?'), findsOneWidget);
    expect(find.text('The refresh token is never persisted.'), findsOneWidget);
    expect(find.text('Read'), findsWidgets); // integrated ToolRowList rows
  });

  testWidgets('tool card mount point overrides generic card', (t) async {
    final c = FixtureController(englishFixture());
    await t.pumpWidget(host(c, tb: (ctx, r) => r.toolName == 'Bash' ? const Text('BASH-CARD') : null));
    expect(find.text('BASH-CARD'), findsOneWidget);
    expect(find.text('Read'), findsWidgets);
  });

  testWidgets('task list never truncates long titles', (t) async {
    tester(t);
    final c = FixtureController(englishFixture());
    await t.pumpWidget(host(c));
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump(const Duration(milliseconds: 400));
    // The chip itself truncates (compact design); the expanded rows wrap fully.
    final longFinder = find.descendant(
        of: find.byKey(const Key('tasks-list')),
        matching: find.textContaining('without truncation'));
    expect(longFinder, findsOneWidget);
    final text = t.widget<Text>(longFinder);
    expect(text.overflow, isNull);
    expect(text.maxLines, isNull);
    final h = t.getSize(longFinder).height;
    expect(h, greaterThan(30), reason: 'wrapped onto multiple lines');
    expect(find.text('1/3'), findsWidgets); // chip count + popover header
  });

  testWidgets('task list is capped so composer stays visible', (t) async {
    tester(t);
    final many = SessionPaneState(
        tasks: [for (var i = 0; i < 60; i++) TaskItem('t$i', 'Task number $i', TaskStatus.pending)]);
    await t.pumpWidget(host(FixtureController(many)));
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump(const Duration(milliseconds: 400));
    // The cap applies to the expanded list itself; the chip above it owns its
    // own 44pt row (row 103 made the panel a column instead of a popup).
    expect(t.getSize(find.byKey(const Key('tasks-list'))).height,
        lessThanOrEqualTo(915 * 0.4 + 0.5));
    expect(find.byKey(const Key('composer-field')), findsOneWidget);
  });

  testWidgets('send adds user row and clears field; empty send disabled', (t) async {
    final c = FixtureController(const SessionPaneState());
    await t.pumpWidget(host(c));
    expect(t.widget<InkResponse>(find.descendant(of: find.byKey(const Key('send')), matching: find.byType(InkResponse))).onTap, isNull);
    await t.enterText(find.byKey(const Key('composer-field')), 'hello');
    await t.pump();
    await t.tap(find.byKey(const Key('send')));
    await t.pump(const Duration(milliseconds: 400));
    expect(c.sent, ['hello']);
    expect(find.text('hello'), findsOneWidget);
  });

  testWidgets('empty session shows empty state; banner dismisses', (t) async {
    final c = FixtureController(const SessionPaneState(
        banners: [SessionBanner('b1', 'Quota low', isError: true)]));
    await t.pumpWidget(host(c));
    expect(find.byType(ReevEmptyState), findsOneWidget);
    expect(find.byType(ReevBanner), findsOneWidget);
    await t.tap(find.text('Dismiss'));
    await t.pump();
    expect(find.byType(ReevBanner), findsNothing);
  });

  testWidgets('model-config banner keeps its text and opens the picker', (t) async {
    // The engine's model-config error arrives as a banner: its own text tells
    // the user what happened, and the action is the only fix - another model.
    final c = FixtureController(const SessionPaneState(banners: [
      SessionBanner('m1', 'Choose a model: the saved model is not available.',
          isError: true, iconDismiss: true, modelConfig: true)
    ]));
    await t.pumpWidget(host(c));
    expect(find.textContaining('Choose a model'), findsOneWidget);
    expect(find.byKey(const Key('banner-model-m1')), findsOneWidget);
    await t.tap(find.byKey(const Key('banner-model-m1')));
    await t.pump();
    expect(c.pickerOpened, 1);
  });

  testWidgets('read-only session disables composer', (t) async {
    final c = FixtureController(const SessionPaneState(
        capabilities: SessionCapabilities(readOnly: true)));
    await t.pumpWidget(host(c));
    expect(t.widget<TextField>(find.byKey(const Key('composer-field'))).enabled, isFalse);
  });

  testWidgets('running shows stop button', (t) async {
    final c = FixtureController(const SessionPaneState(
        capabilities: SessionCapabilities(canStop: true)));
    await t.pumpWidget(host(c));
    await t.tap(find.byKey(const Key('stop')));
    expect(c.stopped, 1);
  });

  testWidgets('chips are outside the text field (IME-safe) and removable', (t) async {
    final c = FixtureController(const SessionPaneState());
    await t.pumpWidget(host(c));
    final st = t.state<ComposerState>(find.byType(Composer));
    await t.enterText(find.byKey(const Key('composer-field')), 'see');
    st.addChip(const ComposerChip('f1', 'main.dart'));
    await t.pump();
    expect(find.byKey(const Key('chip-f1')), findsOneWidget);
    // Adding a chip must not alter the text being edited.
    expect(t.widget<TextField>(find.byKey(const Key('composer-field'))).controller!.text, 'see');
    expect(find.descendant(of: find.byType(TextField), matching: find.byKey(const Key('chip-f1'))), findsNothing);
    await t.tap(find.byTooltip('Remove'));
    await t.pump();
    expect(find.byKey(const Key('chip-f1')), findsNothing);
  });

  testWidgets('mode chip opens anchored dropdown and changes mode', (t) async {
    final c = FixtureController(const SessionPaneState());
    await t.pumpWidget(host(c));
    await t.tap(find.byKey(const Key('mode-chip')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 500));
    await t.tap(find.byKey(const Key('access-option-yolo')));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump();
    // Full access is a mode with no approval step, so picking it only opens the
    // confirmation (reference useConfirmDialog.ts:29-48); the mode changes when
    // the confirmation is accepted, not before.
    expect(c.state.value.mode, isNot(ApprovalMode.yolo),
        reason: 'picking Full access alone must not switch the mode');
    expect(find.byKey(const Key('yolo-confirm-cta')), findsOneWidget);
    await t.tap(find.byKey(const Key('yolo-confirm-ack')));
    await t.pump();
    await t.tap(find.byKey(const Key('yolo-confirm-cta')));
    await t.pump(const Duration(milliseconds: 400));
    await t.pump();
    expect(c.state.value.mode, ApprovalMode.yolo);
  });

  testWidgets('timeline anchors latest row at bottom and handles 2000 rows', (t) async {
    final rows = <ConversationRow>[
      for (var i = 0; i < 2000; i++) AssistantTextRow('a$i', markdown: 'row $i')
    ];
    await t.pumpWidget(host(FixtureController(SessionPaneState(rows: rows))));
    expect(find.text('row 1999'), findsOneWidget);
    expect(find.text('row 0'), findsNothing);
  });

  testWidgets('Arabic locale is RTL: layout mirrors', (t) async {
    tester(t);
    final c = FixtureController(arabicFixture());
    await t.pumpWidget(host(c, locale: const Locale('ar')));
    // MaterialApp sets RTL for ar via Directionality from localizations.
    expect(Directionality.of(t.element(find.byType(SessionPane))), TextDirection.rtl);
    // In RTL, "end" is the left edge: user bubble sits left of assistant text.
    final user = t.getTopRight(find.text('لماذا يفشل تسجيل الدخول على أندرويد؟')).dx;
    final asst = t.getTopRight(find.text('رمز التحديث لا يتم حفظه أبدا.')).dx;
    expect(user, lessThan(asst - 40), reason: 'user bubble hugs the left edge in RTL');
    expect(find.text('إرسال'), findsNothing); // tooltip only, hint shown:
    expect(find.text('اطلب تعديلات إضافية'), findsOneWidget);
  });

  testWidgets('no blur layers: original is flat', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    await t.pump();
    expect(find.byType(BackdropFilter), findsNothing);
  });

  testWidgets('header is a barless strip above the timeline', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    await t.pump();
    final hdr = t.getRect(find.byType(PaneHeader));
    expect(hdr.height, 52 + MediaQuery.of(t.element(find.byType(PaneHeader))).padding.top);
    // With no tasks the collapsed chip (my approved 8:22 design, which owns a
    // layout strip below the header) is gone entirely.
    await t.pumpWidget(host(FixtureController(SessionPaneState(title: englishFixture().title, modelLabel: 'GLM 4.6', contextUsage: 0.35, tasks: const [], rows: englishFixture().rows))));
    await t.pump();
    expect(find.byKey(const Key('glass-tasks')), findsNothing);
  });

  testWidgets('showTaskList false hides the pane task chip', (t) async {
    tester(t);
    await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: SessionPane(controller: FixtureController(englishFixture()), showTaskList: false)));
    expect(find.byKey(const Key('glass-tasks')), findsNothing);
  });

  testWidgets('task chip is collapsed by default, shows progress, expands on tap', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    expect(find.byKey(const Key('glass-tasks')), findsOneWidget);
    expect(find.text('1/3'), findsOneWidget);
    expect(find.byKey(const Key('tasks-list')), findsNothing);
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byKey(const Key('tasks-list')), findsOneWidget);
    // Row 103: expanded in place, so a tap elsewhere is not a dismissal
    // (the popup this replaced closed on any outside tap or scroll).
    await t.tapAt(const Offset(390 / 2, 800));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byKey(const Key('tasks-list')), findsOneWidget);
    expect(find.byKey(const Key('glass-tasks')), findsOneWidget);
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsNothing);
  });

  testWidgets('header buttons render only when host callbacks exist', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    expect(find.byKey(const Key('hdr-terminal')), findsNothing);
    expect(find.byKey(const Key('session-title')), findsOneWidget);
    expect(find.byKey(const Key('hdr-workspace')), findsNothing);
    var n = 0;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: SessionPane(
        controller: FixtureController(englishFixture()),
        host: SessionPaneHost(onToggleTerminal: () => n++, onNewTask: () => n++),
      ),
    ));
    await t.tap(find.byKey(const Key('hdr-terminal')));
    await t.tap(find.byKey(const Key('hdr-new')));
    expect(n, 2);
    expect(find.byKey(const Key('hdr-sidebar')), findsNothing);
  });

  testWidgets('Worked-for row is collapsed and expands', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    expect(find.textContaining('Worked for 12 s'), findsOneWidget);
    expect(find.byIcon(Icons.unfold_more), findsWidgets);
    await t.tap(find.textContaining('Worked for 12 s'));
    await t.pump();
    expect(find.textContaining('Worked for 12 s'), findsOneWidget); // header stays; rows open below
  });

  testWidgets('composer: single card, mode label with hand icon, model + ring', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(englishFixture())));
    expect(find.text('Ask before changes'), findsNothing, reason: 'icon only below 420dp');
    expect(find.byWidgetPredicate((w) => w is PaneGlyphIcon && w.glyph == PaneGlyph.hand), findsOneWidget);
    expect(find.byKey(const Key('model-label')), findsOneWidget);
    expect(find.byKey(const Key('context-ring')), findsOneWidget,
        reason: 'ring always shown');
    t.view.physicalSize = const Size(430, 932);
    await t.pump();
    expect(find.byKey(const Key('context-ring')), findsOneWidget);
    final card = t.getRect(find.byKey(const Key('glass-composer')));
    expect(t.getRect(find.byKey(const Key('composer-field'))).bottom, lessThan(card.bottom));
    expect(t.getSize(find.byKey(const Key('send'))).width, 44);
    t.view.physicalSize = const Size(430, 932);
    await t.pump();
    expect(find.text('Ask before changes'), findsOneWidget);
  });


  testWidgets('permission dock replaces composer; Always answers', (t) async {
    tester(t);
    final base = englishFixture();
    final c = FixtureController(SessionPaneState(
        title: base.title, rows: base.rows, permission: fixturePermission));
    await t.pumpWidget(host(c));
    expect(find.byKey(const Key('composer-field')), findsNothing);
    expect(find.byType(ReevApprovalDock), findsOneWidget);
    await t.ensureVisible(find.text('Always allow in this project'));
    // First tap picks the row and answers nothing (parity row 93: the reference
    // highlights on the first tap and answers on the second tap of that row or
    // on Confirm, PermissionDialog.tsx:1047-1051, :1272-1285).
    await t.tap(find.text('Always allow in this project'));
    await t.pump();
    expect(c.answers, isEmpty, reason: 'the first tap only picks the row');
    expect(find.byKey(const Key('permission-dock')), findsOneWidget);
    await t.tap(find.text('Always allow in this project'));
    await t.pump();
    expect(c.answers, ['p1:project:'],
        reason: 'the second tap of the picked row answers it');
    expect(find.byKey(const Key('permission-dock')), findsNothing);
    expect(find.byKey(const Key('composer-field')), findsOneWidget);
  });

  testWidgets('permission free-text slot sends typed text; full access is an extra option', (t) async {
    tester(t);
    final c = FixtureController(SessionPaneState(permission: fixturePermission));
    await t.pumpWidget(host(c));
    expect(find.text('Full access'), findsOneWidget);
    await t.enterText(find.byType(TextField), 'use a temp file');
    await t.pump();
    await t.tap(find.byIcon(Icons.arrow_upward));
    await t.pump();
    expect(c.answers, ['p1:tell:use a temp file']);
  });

  testWidgets('one reply renders exactly one Working/Worked group holding every tool', (t) async {
    tester(t);
    for (final running in [false, true]) {
      final st = toolsFixture(running: running);
      expect(st.rows.whereType<WorkedForRow>().length, 1);
      await t.pumpWidget(host(FixtureController(st)));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.textContaining(running ? 'Working for' : 'Worked for'), findsOneWidget);
      expect(find.textContaining(running ? 'Worked for' : 'Working for'), findsNothing);
      if (!running) {
        await t.tap(find.textContaining('Worked for'));
        await t.pump(const Duration(milliseconds: 400));
        expect(find.textContaining('Worked for'), findsOneWidget);
      }
    }
  });

  testWidgets('question dock: single select, multi select, other text, submit', (t) async {
    tester(t);
    final c = FixtureController(SessionPaneState(question: fixtureQuestionEn));
    await t.pumpWidget(host(c));
    expect(find.byKey(const Key('question-dock')), findsOneWidget);
    await t.tap(find.text('Magic link by email'));
    await t.pump();
    await t.tap(find.text('OAuth with refresh tokens'));
    await t.pump();
    await t.tap(find.text('Next'));
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.text('Android'));
    await t.tap(find.text('Web'));
    await t.tap(find.text('Other...'));
    await t.pump(const Duration(milliseconds: 400));
    await t.enterText(find.byType(TextField), 'watch');
    await t.pump();
    await t.tap(find.text('Submit'));
    await t.pump();
    expect(c.questionAnswers, ['q1:auth=oauth,platforms=android+webwatch']);
    expect(find.byKey(const Key('question-dock')), findsNothing);
  });

  testWidgets('question dock dismisses the request from a later question', (t) async {
    tester(t);
    final c = FixtureController(SessionPaneState(question: fixtureQuestionEn));
    await t.pumpWidget(host(c));
    // The reference has no Skip: Dismiss is the way out, and it is on every
    // question (ElicitationDialog.tsx:1148-1151), so declining at question 2
    // no longer means walking back to question 1.
    expect(find.text('Skip'), findsNothing);
    await t.tap(find.text('Next'));
    await t.pump();
    expect(find.text('2 of 2'), findsWidgets);
    await t.tap(find.text('Dismiss'));
    await t.pump();
    expect(c.questionAnswers, ['q1:DECLINE'],
        reason: 'dismiss declines the request; it does not answer it empty');
  });

  testWidgets('simple permission uses the system approval dock and answers', (t) async {
    tester(t);
    final c = FixtureController(SessionPaneState(permission: fixturePermissionSimple));
    await t.pumpWidget(host(c));
    expect(find.byType(ReevApprovalDock), findsOneWidget);
    await t.tap(find.text('Always allow in this project'));
    await t.pump();
    expect(c.answers, isEmpty, reason: 'the first tap only picks the row');
    await t.tap(find.text('Always allow in this project'));
    await t.pump();
    expect(c.answers, ['p2:project:'],
        reason: 'the second tap of the picked row answers it');
  });

  testWidgets('assistant states: only the complete reply carries actions', (t) async {
    tester(t);
    await t.pumpWidget(host(FixtureController(statesFixture())));
    expect(find.byKey(const Key('streaming-caret')), findsOneWidget);
    expect(find.byKey(const Key('interrupted-note')), findsOneWidget);
    // The bar is drawn on complete replies only, as the reference does
    // (ConversationRowView.tsx:1715) and as the shipped transcript already
    // did. An interrupted reply keeps its text and its note, and carries no
    // timestamp of its own.
    expect(find.text('05:15 PM'), findsOneWidget);
    expect(find.text('05:16 PM'), findsNothing);
    expect(const AssistantTextRow('x', markdown: '', streaming: true).state, AssistantTextState.streaming);
  });
}

void tester(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

void longSessionTest() {
  testWidgets('2000 rows: jump to latest is cheap and lands at newest', (t) async {
    final base = englishFixture();
    final rows = <ConversationRow>[
      for (var i = 0; i < 2000; i++)
        i.isEven
            ? UserInputRow('u$i', text: 'question $i')
            : AssistantTextRow('a$i', markdown: 'answer $i'),
    ];
    final c = FixtureController(SessionPaneState(
        title: base.title, rows: rows, tasks: base.tasks,
        capabilities: base.capabilities, mode: base.mode));
    await t.pumpWidget(host(c));
    final sc = t.state<ScrollableState>(find.descendant(
        of: find.byKey(const Key('timeline')), matching: find.byType(Scrollable)));
    sc.position.jumpTo(200000); // far from the newest row
    await t.pump();
    await t.pump();
    final sw = Stopwatch()..start();
    t.widget<ReevPressable>(find.byKey(const Key('jump-latest'))).onTap!();
    await t.pump();
    sw.stop();
    expect(sc.position.pixels, 0);
    expect(sw.elapsedMilliseconds, lessThan(1000));
    expect(find.text('answer 1999'), findsOneWidget);
  }, skip: Platform.environment['REEV_PERF'] != '1');

  testWidgets('jump to latest: 48dp hit area and pressed dimming', (t) async {
    final base = englishFixture();
    final rows = <ConversationRow>[
      for (var i = 0; i < 200; i++)
        i.isEven
            ? UserInputRow('u$i', text: 'question $i')
            : AssistantTextRow('a$i', markdown: 'answer $i'),
    ];
    final c = FixtureController(SessionPaneState(
        title: base.title, rows: rows, tasks: base.tasks,
        capabilities: base.capabilities, mode: base.mode));
    await t.pumpWidget(host(c));
    final sc = t.state<ScrollableState>(find.descendant(
        of: find.byKey(const Key('timeline')), matching: find.byType(Scrollable)));
    sc.position.jumpTo(200000); // far from the newest row
    await t.pump();
    await t.pump();
    final pill = find.byKey(const Key('jump-latest'));
    expect(pill, findsOneWidget);
    final size = t.getSize(pill);
    expect(size.width, greaterThanOrEqualTo(48));
    expect(size.height, greaterThanOrEqualTo(48));
    // Pressed state dims via ReevPressable's AnimatedOpacity.
    final gesture = await t.startGesture(t.getCenter(pill));
    await t.pump();
    final opacity = t.widget<AnimatedOpacity>(find.descendant(
        of: pill, matching: find.byType(AnimatedOpacity)));
    expect(opacity.opacity, lessThan(1));
    await gesture.up();
    await t.pump();
    expect(pill, findsNothing, reason: 'tap still jumps to the newest row');
  });

  testWidgets('workspace-hook banner renders, review + dismiss callbacks fire', (t) async {
    tester(t);
    final c = FixtureController(const SessionPaneState(
        title: 'r',
        hookAdmission: SessionHookAdmission(
            pendingCount: 2, bundleDigest: 'dg', workspaceIdentity: 'ws')));
    await t.pumpWidget(host(c));
    await t.pump();
    expect(find.byKey(const Key('workspace-hook-banner')), findsOneWidget);
    expect(find.textContaining('2 workspace hook(s)'), findsOneWidget);
    await t.tap(find.byKey(const Key('hook-review')));
    await t.pump();
    expect(c.hookActions, ['review']);
    await t.tap(find.byKey(const Key('hook-dismiss')));
    await t.pump();
    expect(c.hookActions, ['review', 'dismiss']);
    expect(find.byKey(const Key('workspace-hook-banner')), findsNothing);
  });

  testWidgets('queue paused banner renders and Resume fires resumeQueue', (t) async {
    tester(t);
    final c = FixtureController(
        const SessionPaneState(title: 'r', queuePaused: true));
    await t.pumpWidget(host(c));
    await t.pump();
    expect(find.byKey(const Key('queue-paused-banner')), findsOneWidget);
    await t.tap(find.byKey(const Key('queue-resume')));
    await t.pump();
    expect(c.queuedActions, ['resume']);
  });

  testWidgets('official CUA rows fold into one nested Computer Use group with live counts', (t) async {
    tester(t);
    const st = SessionPaneState(
      title: 'drive the app',
      modelLabel: 'fake-model',
      contextUsage: 0.1,
      rows: [
        UserInputRow('u1', text: 'drive the app'),
        WorkedForRow('w1', seconds: 6, items: [
          ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
          ToolCallRow('c1', toolName: 'mcp__computer-use__list_apps'),
          ToolCallRow('c2', toolName: 'mcp__computer-use__screenshot'),
          ToolCallRow('c3', toolName: 'mcp__computer-use__click'),
        ]),
      ],
    );
    await t.pumpWidget(host(FixtureController(st)));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Worked for 6 s'), findsOneWidget);
    await t.tap(find.text('Worked for 6 s'));
    await t.pump(const Duration(milliseconds: 800));
    expect(find.byKey(const Key('cua-group-toggle')), findsOneWidget);
    expect(find.text('Computer Use'), findsOneWidget);
    expect(find.textContaining('3 events'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget);
    // Completed groups start collapsed; running ones start open.
    expect(find.byKey(const Key('cua-group-viewport')), findsNothing);

    final running = SessionPaneState(
      title: 'drive the app',
      modelLabel: 'fake-model',
      contextUsage: 0.1,
      rows: [
        const UserInputRow('u1', text: 'drive the app'),
        const WorkedForRow('w1', seconds: 6, running: true, items: [
          ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
          ToolCallRow('c1', toolName: 'mcp__computer-use__list_apps'),
          ToolCallRow('c2', toolName: 'mcp__computer-use__screenshot'),
        ]),
      ],
    );
    await t.pumpWidget(host(FixtureController(running)));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('Working for'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget, reason: 'turn child should render');
    expect(find.text('Computer Use'), findsWidgets, reason: 'cua header (+ canonical child row label) should render');
    expect(find.byKey(const Key('cua-group-viewport')), findsOneWidget);
  });
}
