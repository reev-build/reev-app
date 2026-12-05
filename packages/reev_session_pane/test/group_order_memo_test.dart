// Order and open state of a turn group.
//  - an action item (failed call, waiting approval) sits where it happened
//    while the group is open, and is lifted out only while it is closed;
//  - a group's open state survives its row being disposed by the lazy list.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/group_open_memo.dart';

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

List<ConversationRow> _rows({required bool running}) => [
      const UserInputRow('u1', text: 'go'),
      WorkedForRow('w1', seconds: 6, running: running, items: const [
        ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
        ToolCallRow('t2', toolName: 'Bash', needsAction: true),
        ToolCallRow('t3', toolName: 'Read', payload: {'path': 'b.dart'}),
      ]),
      const AssistantTextRow('a1', markdown: 'final answer'),
    ];

void main() {
  testWidgets('open group: the failed call sits between the calls around it',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TimelineView(rows: _rows(running: true))));
    await t.pump(const Duration(milliseconds: 400));
    final reads = find.text('Read');
    expect(reads, findsNWidgets(2));
    expect(find.text('Terminal'), findsOneWidget);
    final first = t.getTopLeft(reads.at(0)).dy;
    final second = t.getTopLeft(reads.at(1)).dy;
    final term = t.getTopLeft(find.text('Terminal')).dy;
    final lo = first < second ? first : second;
    final hi = first < second ? second : first;
    expect(term, greaterThan(lo), reason: 'ran after the first read');
    expect(term, lessThan(hi), reason: 'ran before the second read');
  });

  testWidgets('closed group: the failed call is lifted out, the rest hidden',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TimelineView(rows: _rows(running: false))));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Terminal'), findsOneWidget);
    expect(find.text('Read'), findsNothing);
    await t.tap(find.textContaining('Worked for'));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Read'), findsNWidgets(2));
    expect(find.text('Terminal'), findsOneWidget,
        reason: 'one copy: inline now, not also below the header');
  });

  testWidgets('an expanded group is still expanded after it was scrolled away',
      (t) async {
    t.view.physicalSize = const Size(360, 600);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final rows = <ConversationRow>[
      const UserInputRow('u0', text: 'go'),
      const WorkedForRow('w1', seconds: 6, items: [
        ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
      ]),
      for (var i = 0; i < 40; i++)
        AssistantTextRow('a$i', markdown: 'filler line number $i ' * 8),
    ];
    await t.pumpWidget(_app(TimelineView(rows: rows)));
    await t.pump(const Duration(milliseconds: 400));
    final pos = t.state<ScrollableState>(find.byType(Scrollable).first).position;
    pos.jumpTo(pos.maxScrollExtent); // oldest rows (the group) in view
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.textContaining('Worked for'));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Read'), findsOneWidget);

    pos.jumpTo(0); // newest rows: the group is far outside the cache extent
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsNothing,
        reason: 'the row was disposed, which is what loses state');

    pos.jumpTo(pos.maxScrollExtent);
    await t.pump(const Duration(milliseconds: 600));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget, reason: 'still expanded');
  });

  test('GroupOpenStore is bounded and keeps the newest entries', () {
    final s = GroupOpenStore(capacity: 2);
    s.set('a', open: true, userTouched: true);
    s.set('b', open: false, userTouched: false);
    s.set('c', open: true, userTouched: false);
    expect(s.length, 2);
    expect(s.get('a'), isNull);
    expect(s.get('c')!.open, isTrue);
  });
}
