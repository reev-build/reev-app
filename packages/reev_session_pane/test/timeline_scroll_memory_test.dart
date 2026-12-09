import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';
import 'package:reev_session_pane/src/widgets/timeline_scroll_memory.dart';

// Row 88: returning to a conversation after reading another one. The reference
// remembers each session's scroll position and restores it on return
// (ConversationTimeline.tsx:1379-1404, chatSessionScrollMemory.ts @82a618d4);
// ours used to always come back pinned to the newest row.
void main() {
  List<ConversationRow> rows() => [
        for (var i = 0; i < 40; i++)
          UserInputRow('u$i', text: 'older message number $i'),
        const AssistantTextRow('a1',
            markdown: 'newest answer', timeLabel: '01:00 PM'),
      ];

  Widget timeline(String key, TimelineScrollMemory mem) => MaterialApp(
        theme: ReevTheme.zaiDark(),
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        home: Scaffold(
          body: TimelineView(
            rows: rows(),
            memoryKey: key,
            scrollMemory: mem,
          ),
        ),
      );

  double offset(WidgetTester t) =>
      t.state<ScrollableState>(find.byType(Scrollable).first).position.pixels;

  testWidgets('coming back to a session restores the reading position',
      (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final mem = TimelineScrollMemory();

    await t.pumpWidget(timeline('a', mem));
    await t.pump(const Duration(milliseconds: 400));
    await t.drag(find.byType(Scrollable).first, const Offset(0, 600));
    await t.pump(const Duration(milliseconds: 400));
    final readAt = offset(t);
    expect(readAt, greaterThan(80),
        reason: 'the drag must leave the newest row, or the case is not covered');

    // Session B has no memory of its own: it opens on the newest row.
    await t.pumpWidget(timeline('b', mem));
    await t.pump(const Duration(milliseconds: 400));
    expect(offset(t), 0, reason: 'a session never read starts at the newest row');

    // Back to A: where the user was reading, not the newest row.
    await t.pumpWidget(timeline('a', mem));
    await t.pump(const Duration(milliseconds: 400));
    expect(offset(t), closeTo(readAt, 1.0),
        reason: 'returning to a session must restore its reading position');
  });

  test('a session read at the bottom is forgotten, not remembered', () {
    final mem = TimelineScrollMemory();
    mem.save('a', 420);
    expect(mem.offsetFor('a'), 420);
    mem.forget('a');
    expect(mem.offsetFor('a'), isNull);
  });

  test('the store keeps the newest entries and drops the oldest', () {
    final mem = TimelineScrollMemory(maxEntries: 2);
    mem.save('a', 1);
    mem.save('b', 2);
    mem.save('a', 3); // touched, so 'b' is now the oldest
    mem.save('c', 4);
    expect(mem.offsetFor('a'), 3);
    expect(mem.offsetFor('c'), 4);
    expect(mem.offsetFor('b'), isNull);
    expect(mem.entryCount, 2);
  });

  testWidgets('the pane hands its session key to the timeline', (t) async {
    final c = FixtureController(const SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [
        AssistantTextRow('a1', markdown: 'hi', timeLabel: '01:00 PM'),
      ],
    ));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c, memoryKey: 'session-a'),
    ));
    await t.pump(const Duration(milliseconds: 200));
    expect(t.widget<TimelineView>(find.byType(TimelineView)).memoryKey,
        'session-a');
  });
}
