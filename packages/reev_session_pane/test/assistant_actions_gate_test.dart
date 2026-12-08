// The assistant action bar belongs to a complete reply that is the turn's
// tail, not to a row that happens to carry a timestamp.
//
// Reference: ConversationRowView draws the bar on
// `row.state === "complete" && !hideActions && !deferActions`
// (v4/ConversationRowView.tsx:1715 @82a618d4) and the time is one item inside
// that bar (:1558). The pane's default row used to gate the bar on
// `timeLabel != null`, which made the timestamp the switch that drew it: a
// reply with no time had no copy, fork or anchor at all.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(SessionPaneController c, {RowBuilder? rowBuilder}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(
          controller: c, host: const SessionPaneHost(), rowBuilder: rowBuilder),
    );

FixtureController _controller(AssistantTextRow row) =>
    FixtureController(SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [row],
    ));

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

void main() {
  testWidgets('a complete reply with no timestamp still has its bar',
      (t) async {
    _phone(t);
    await t.pumpWidget(_app(_controller(
        const AssistantTextRow('a1', markdown: 'the answer'))));
    expect(find.byTooltip('Copy'), findsOneWidget);
    expect(find.byTooltip('Anchor'), findsOneWidget);
  });

  testWidgets('the timestamp is content inside the bar, not the switch',
      (t) async {
    _phone(t);
    await t.pumpWidget(_app(_controller(const AssistantTextRow('a1',
        markdown: 'the answer', timeLabel: '05:15 PM'))));
    expect(find.byTooltip('Copy'), findsOneWidget);
    expect(find.text('05:15 PM'), findsOneWidget);
  });

  testWidgets('a mid-turn segment carries no bar', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_controller(const AssistantTextRow('a1',
        markdown: 'still working', timeLabel: '05:15 PM', hideActions: true))));
    expect(find.byTooltip('Copy'), findsNothing);
    expect(find.text('05:15 PM'), findsNothing);
  });

  testWidgets('a streaming reply carries no bar', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_controller(const AssistantTextRow('a1',
        markdown: 'half an answer', streaming: true, timeLabel: '05:15 PM'))));
    expect(find.byTooltip('Copy'), findsNothing);
  });

  testWidgets('a host-built row is not given a second bar', (t) async {
    _phone(t);
    // The host returns the pane's own default view, which already carries the
    // bar. Appending another one under it is the duplicate this pins.
    await t.pumpWidget(_app(
      _controller(const AssistantTextRow('a1',
          markdown: 'the answer', timeLabel: '05:15 PM')),
      rowBuilder: (ctx, row, def) => row is AssistantTextRow ? def : null,
    ));
    expect(find.byTooltip('Copy'), findsOneWidget);
    expect(find.text('05:15 PM'), findsOneWidget);
  });
}
