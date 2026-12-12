import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Widget app(Widget child, {bool rtl = false}) {
  return hostApp(
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    builder: (context, c) => Directionality(
      textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
      child: c!,
    ),
    home: Scaffold(
      body: Align(
        alignment: Alignment.topCenter,
        child: SizedBox(width: 390, child: child),
      ),
    ),
  );
}


/// d206b: the panel now starts collapsed as a capsule (reference
/// `variant === "mini"`); tap it to get the expanded card.
Future<void> expandPanel(WidgetTester t) async {
  final capsule = find.byKey(const Key('status-capsule'));
  if (capsule.evaluate().isNotEmpty) {
    await t.tap(capsule);
    // The live working indicator animates forever, so settle by time, not
    // by quiescence.
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
  }
}

void main() {
  testWidgets(
      'a work whose title is its own id draws the fallback name, not the id',
      (t) async {
    // The reference's unnamed test is `title == workId`, not isEmpty
    // (ConversationStatusPanel.tsx:1135, and the model's note on the title
    // field: core's fallback chain ends at the task id and the projection
    // copies a description into title verbatim, so title == id is the only
    // reliable signal). A check that only looked at isEmpty would pass every
    // other case in this file and still show the reader an engine id.
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(workId: 'run-7', title: 'run-7', kind: 'workflow'),
    ])));
    await expandPanel(t);
    expect(find.text('run-7'), findsNothing);
    expect(find.text('Workflow script'), findsOneWidget);
  });

  testWidgets('a work with no title at all draws the fallback name too',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(workId: 'run-8', title: '', kind: 'bash'),
    ])));
    await expandPanel(t);
    expect(find.text('run-8'), findsNothing);
    expect(find.text('Workflow script'), findsOneWidget);
  });

  testWidgets('a named work still draws its own title', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(
          workId: 'run-7', title: 'Migrate settings', kind: 'workflow'),
    ])));
    await expandPanel(t);
    expect(find.text('Migrate settings'), findsOneWidget);
    expect(find.text('Workflow script'), findsNothing);
  });

  testWidgets('works section is absent when there is no running work', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true)));
    await expandPanel(t);
    expect(find.byKey(const Key('status-panel-works-header')), findsNothing);
    expect(find.text('Background work (0)'), findsNothing);
  });

  testWidgets('works section: header carries the count, rows carry title and steps',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(
          workId: 'run-1', title: 'Migrate settings to the new schema', kind: 'workflow', settled: 3, total: 5),
      ReevBackgroundWorkItem(workId: 'run-2', title: 'pnpm test --filter session', kind: 'bash'),
    ])));
    await expandPanel(t);
    expect(find.text('Background work (2)'), findsOneWidget);
    expect(find.text('Migrate settings to the new schema'), findsOneWidget);
    expect(find.text('pnpm test --filter session'), findsOneWidget);
    expect(find.text('\u20663/5\u2069'), findsOneWidget);
  });

  testWidgets('works rows are read-only: no button, no tap target, no cancel',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(workId: 'run-1', title: 'A running workflow', kind: 'workflow'),
    ])));
    await expandPanel(t);
    // The reference hides Stop when no cancel handler is wired, and we have no
    // cancelBackgroundWork at all. The card's own chrome is the only tappable
    // thing: the display-mode menu (d238) and the collapse control (d206b),
    // both in the header, never on a work row.
    expect(find.byType(ButtonStyleButton), findsNothing);
    expect(find.byType(InkWell), findsNWidgets(2));
    expect(find.byKey(const Key('status-collapse')), findsOneWidget);
    expect(find.byKey(const Key('status-display-menu')), findsOneWidget);
    final onWorksRow = find.descendant(
      of: find.byKey(const Key('status-panel-works-header')),
      matching: find.byType(InkWell),
    );
    expect(onWorksRow, findsNothing);
    expect(find.bySemanticsLabel(RegExp('stop|cancel', caseSensitive: false)), findsNothing);
  });

  testWidgets('Arabic header keeps the count and the Arabic wording', (t) async {
    await t.pumpWidget(app(
        const ReevStatusPanel(running: true, works: [
          ReevBackgroundWorkItem(workId: 'run-1', title: 'مهمة'),
        ]),
        rtl: true));
    await expandPanel(t);
    expect(find.text('العمل في الخلفية (1)'), findsOneWidget);
  });

  testWidgets('Stop shows only for a running, cancellable work with a handler',
      (t) async {
    final cancelled = <String>[];
    await t.pumpWidget(app(ReevStatusPanel(
      running: true,
      onCancelWork: (id) async {
        cancelled.add(id);
        return null;
      },
      works: const [
        ReevBackgroundWorkItem(workId: 'run-1', title: 'Running work', cancellable: true),
        ReevBackgroundWorkItem(workId: 'run-2', title: 'Finished work'),
      ],
    )));
    await expandPanel(t);
    expect(find.byKey(const Key('status-panel-work-stop-run-1')), findsOneWidget);
    expect(find.byKey(const Key('status-panel-work-stop-run-2')), findsNothing);
    await t.tap(find.byKey(const Key('status-panel-work-stop-run-1')));
    expect(cancelled, ['run-1']);
  });

  testWidgets('no handler means no Stop anywhere, even on a cancellable work',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(workId: 'run-1', title: 'Running work', cancellable: true),
    ])));
    await expandPanel(t);
    expect(find.byKey(const Key('status-panel-work-stop-run-1')), findsNothing);
    expect(find.byType(TextButton), findsNothing);
  });

  testWidgets('every work row has the same height, with or without Stop',
      (t) async {
    await t.pumpWidget(app(ReevStatusPanel(
      running: true,
      onCancelWork: (id) async => null,
      works: const [
        ReevBackgroundWorkItem(workId: 'run-1', title: 'Running and cancellable', cancellable: true),
        ReevBackgroundWorkItem(workId: 'run-2', title: 'Running, not cancellable'),
        ReevBackgroundWorkItem(workId: 'run-3', title: 'Short', cancellable: true),
      ],
    )));
    await expandPanel(t);
    final heights = [
      for (final id in ['run-1', 'run-2', 'run-3'])
        t.getSize(find.byKey(Key('status-panel-work-$id'))).height
    ];
    expect(heights.toSet(), hasLength(1),
        reason: 'a work row must not change height when Stop appears or goes');
    expect(heights.first, greaterThanOrEqualTo(44));
  });

  // The panel's Stop is the control the user is likelier to press than the row's,
  // and it had the same defect: a refusal went nowhere, so the run kept going and
  // the panel said nothing. The sentence is the hub's own, drawn on the panel.
  testWidgets('a refused Stop puts the host sentence on the panel', (t) async {
    final cancelled = <String>[];
    await t.pumpWidget(app(ReevStatusPanel(
      running: true,
      onCancelWork: (id) async {
        cancelled.add(id);
        return 'That run already finished.';
      },
      works: const [
        ReevBackgroundWorkItem(
            workId: 'run-1', title: 'Running work', cancellable: true),
      ],
    )));
    await expandPanel(t);

    await t.tap(find.byKey(const Key('status-panel-work-stop-run-1')));
    await t.pump();
    await t.pump();

    expect(cancelled, ['run-1']);
    expect(find.byKey(const Key('status-panel-work-stop-refusal')), findsOneWidget);
    expect(find.text('That run already finished.'), findsOneWidget);

    // And the control is pressable again: the press that was refused did not
    // leave the panel in a state it cannot leave.
    await t.tap(find.byKey(const Key('status-panel-work-stop-run-1')));
    await t.pump();
    await t.pump();
    expect(cancelled, ['run-1', 'run-1']);
  });

  testWidgets('an accepted Stop says nothing', (t) async {
    await t.pumpWidget(app(ReevStatusPanel(
      running: true,
      onCancelWork: (id) async => null,
      works: const [
        ReevBackgroundWorkItem(
            workId: 'run-1', title: 'Running work', cancellable: true),
      ],
    )));
    await expandPanel(t);
    await t.tap(find.byKey(const Key('status-panel-work-stop-run-1')));
    await t.pump();
    await t.pump();
    expect(find.byKey(const Key('status-panel-work-stop-refusal')), findsNothing);
  });

  group('elapsed label on a background work row', () {
    // Reference ConversationStatusPanel.tsx:1011 + BackgroundTaskElapsedLabel
    // .tsx:9-30: now - work.startedAt, seconds floored, never below 1.
    final base = DateTime.utc(2026, 12, 9, 12);
    Widget panel(List<ReevBackgroundWorkItem> works, {bool rtl = false}) =>
        ReevRowClock(
          now: () => base,
          child: app(ReevStatusPanel(running: true, works: works), rtl: rtl),
        );
    Finder elapsed(String id) =>
        find.byKey(Key('status-panel-work-elapsed-$id'));

    testWidgets('minutes and seconds come from the wire start, not the first draw',
        (t) async {
      await t.pumpWidget(panel([
        ReevBackgroundWorkItem(
            workId: 'b1',
            title: 'pnpm test',
            kind: 'bash',
            startedAt: base.subtract(const Duration(seconds: 192))),
      ]));
      await expandPanel(t);
      expect(find.text('Running for 3m 12s'), findsOneWidget);
    });

    testWidgets('under a minute shows seconds; under one second shows 1s',
        (t) async {
      await t.pumpWidget(panel([
        ReevBackgroundWorkItem(
            workId: 'b1',
            title: 'a',
            kind: 'bash',
            startedAt: base.subtract(const Duration(seconds: 45))),
        ReevBackgroundWorkItem(
            workId: 'b2',
            title: 'b',
            kind: 'bash',
            startedAt: base.subtract(const Duration(milliseconds: 300))),
      ]));
      await expandPanel(t);
      expect(find.text('Running for 45s'), findsOneWidget);
      expect(find.text('Running for 1s'), findsOneWidget);
    });

    testWidgets('a work with no wire start shows no elapsed label', (t) async {
      await t.pumpWidget(panel(const [
        ReevBackgroundWorkItem(workId: 'b1', title: 'no start', kind: 'bash'),
      ]));
      await expandPanel(t);
      expect(find.text('no start'), findsOneWidget);
      expect(elapsed('b1'), findsNothing);
      expect(find.textContaining('Running for'), findsNothing);
    });

    testWidgets('the label re-reads the clock every second', (t) async {
      var now = base;
      await t.pumpWidget(ReevRowClock(
        now: () => now,
        child: app(ReevStatusPanel(running: true, works: [
          ReevBackgroundWorkItem(
              workId: 'b1', title: 'a', kind: 'bash', startedAt: base),
        ])),
      ));
      await expandPanel(t);
      expect(find.text('Running for 1s'), findsOneWidget);
      now = base.add(const Duration(seconds: 75));
      await t.pump(const Duration(seconds: 1));
      expect(find.text('Running for 1m 15s'), findsOneWidget);
    });

    testWidgets('Arabic copy, and the row keeps its title and the clock in RTL',
        (t) async {
      await t.pumpWidget(panel([
        ReevBackgroundWorkItem(
            workId: 'b1',
            title: 'اختبار',
            kind: 'bash',
            startedAt: base.subtract(const Duration(seconds: 192))),
      ], rtl: true));
      await expandPanel(t);
      expect(find.text('قيد التشغيل منذ 3 د 12 ث'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  });
}
