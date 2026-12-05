// Status panel "Progress" section: the session's todo list at the top of the
// pane, windowed like the reference (three rows above six items, with folds).
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

List<ReevPlanItem> items(int n, {int done = 1, int running = 1}) => [
      for (var i = 0; i < n; i++)
        ReevPlanItem(
          'p$i',
          'Step number $i',
          i < done
              ? ReevPlanStatus.completed
              : i == done + running - 1
                  ? ReevPlanStatus.inProgress
                  : ReevPlanStatus.pending,
        ),
    ];

Widget host(Widget child) => hostApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );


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
  testWidgets('title, done/total and one row per step', (t) async {
    await t.pumpWidget(host(ReevStatusPlanSection(items: items(4))));
    await expandPanel(t);
    expect(find.text('Progress'), findsOneWidget);
    expect(find.text('\u20661/4\u2069'), findsOneWidget);
    for (var i = 0; i < 4; i++) {
      expect(find.text('Step number $i'), findsOneWidget);
    }
    // The finished step is struck through, the running one is not.
    final doneText = t.widget<Text>(find.text('Step number 0'));
    expect(doneText.style?.decoration, TextDecoration.lineThrough);
    final runText = t.widget<Text>(find.text('Step number 1'));
    expect(runText.style?.decoration, isNot(TextDecoration.lineThrough));
  });

  testWidgets('above six steps: three-row window with folds that expand',
      (t) async {
    await t.pumpWidget(host(ReevStatusPlanSection(items: items(10))));
    await expandPanel(t);
    expect(find.text('Progress'), findsOneWidget);
    // Window around the running step (index 1): 1..3; step 0 folds above.
    expect(find.text('1 earlier'), findsOneWidget);
    expect(find.text('Step number 1'), findsOneWidget);
    expect(find.text('Step number 2'), findsOneWidget);
    expect(find.text('Step number 3'), findsOneWidget);
    expect(find.text('Step number 5'), findsNothing);
    // Steps 4..9 fold into one row.
    expect(find.text('6 later'), findsOneWidget);
    await t.tap(find.byKey(const Key('status-plan-later')));
    await t.pumpAndSettle();
    expect(find.text('Step number 5'), findsOneWidget);
    expect(find.text('Step number 9'), findsOneWidget);
  });

  testWidgets('the count turns success-colored when everything is done',
      (t) async {
    await t.pumpWidget(host(ReevStatusPlanSection(items: items(3, done: 3))));
    await expandPanel(t);
    expect(find.text('\u20663/3\u2069'), findsOneWidget);
    final ctx = t.element(find.text('\u20663/3\u2069'));
    final success = Theme.of(ctx).extension<ReevColors>()!.success;
    final c = t.widget<Text>(find.text('\u20663/3\u2069'));
    expect(c.style?.color, success);
  });

  testWidgets('an empty plan renders nothing', (t) async {
    await t.pumpWidget(host(const ReevStatusPlanSection(items: [])));
    await expandPanel(t);
    expect(find.text('Progress'), findsNothing);
  });

  test('window keeps three rows and back-fills near the end', () {
    final w = planWindow(items(10, done: 9));
    expect(w.compact, isTrue);
    expect(w.focus, hasLength(3));
    expect(w.following, isEmpty);
    expect(w.preceding, hasLength(7));
  });
}
