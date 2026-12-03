// Turn-complete transition collapses the work group in place; tapping the
// "Worked for" row expands it again.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

SessionPaneState _st({required bool running}) => SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [
        const UserInputRow('u1', text: 'go'),
        WorkedForRow('w1', seconds: 6, running: running, items: const [
          ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
        ]),
        const AssistantTextRow('a1', markdown: 'final answer', timeLabel: '01:00 PM'),
      ],
    );

void main() {
  scrollOffTests();
  testWidgets('running -> done collapses; tap expands', (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final c = FixtureController(_st(running: true));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Working for'), findsOneWidget);
    expect(find.text('Read'), findsOneWidget, reason: 'open while running');

    (c.state as ValueNotifier<SessionPaneState>).value = _st(running: false);
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsNothing, reason: 'collapsed on completion');
    expect(find.text('final answer'), findsOneWidget);

    await t.tap(find.textContaining('Worked for'));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Read'), findsOneWidget, reason: 'tap expands');
  });

  testWidgets('a failed call stays visible while the group is collapsed',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    SessionPaneState st({required bool needsAction}) => SessionPaneState(
          title: 't',
          modelLabel: 'm',
          rows: [
            const UserInputRow('u1', text: 'go'),
            WorkedForRow('w1', seconds: 6, items: [
              const ToolCallRow('t1', toolName: 'Read',
                  payload: {'path': 'a.dart'}),
              ToolCallRow('t2', toolName: 'Bash', needsAction: needsAction),
            ]),
            const AssistantTextRow('a1', markdown: 'final answer',
                timeLabel: '01:00 PM'),
          ],
        );
    final c = FixtureController(st(needsAction: false));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsNothing, reason: 'collapsed on completion');
    expect(find.text('Terminal'), findsNothing, reason: 'nothing to act on yet');

    // Same call, now failed or waiting on the user.
    (c.state as ValueNotifier<SessionPaneState>).value = st(needsAction: true);
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Terminal'), findsOneWidget,
        reason: 'an action item must not hide behind the collapse');
    expect(find.text('Read'), findsNothing,
        reason: 'ordinary rows stay collapsed');

    await t.tap(find.textContaining('Worked for'));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Read'), findsOneWidget, reason: 'tap expands');
    expect(find.text('Terminal'), findsOneWidget);
  });
}

void scrollOffTests() {
  testWidgets('group completing below the viewport does not shift what is read',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    SessionPaneState st(bool running) => SessionPaneState(
          title: 't',
          modelLabel: 'm',
          rows: [
            for (var i = 0; i < 30; i++)
              UserInputRow('u$i', text: 'older message number $i'),
            WorkedForRow('w1', seconds: 6, running: running, items: const [
              ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
              ToolCallRow('t2', toolName: 'Read', payload: {'path': 'b.dart'}),
              ToolCallRow('t3', toolName: 'Read', payload: {'path': 'c.dart'}),
            ]),
            const AssistantTextRow('a1', markdown: 'final answer', timeLabel: '01:00 PM'),
          ],
        );
    final c = FixtureController(st(true));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    // Scroll up (away from the bottom) so the group is below the viewport.
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 900));
    await t.pump(const Duration(milliseconds: 400));
    final probe = find.textContaining('older message number').first;
    final before = t.getTopLeft(probe).dy;
    final label = (t.widget(probe) as Text).data;
    (c.state as ValueNotifier<SessionPaneState>).value = st(false);
    await t.pump(const Duration(milliseconds: 600));
    final again = find.text(label!);
    expect(again, findsOneWidget);
    expect(t.getTopLeft(again).dy, closeTo(before, 0.5),
        reason: 'visible row must not move when a group below completes');
  });
}
