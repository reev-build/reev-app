// Row actions on a real session screen: what is offered, and what the control
// does when it is taken.
//
// The gates were analyzer-clean and unasserted, which is the shape that stays
// right until somebody changes one condition and then goes wrong silently.
// These are the assertions for the bash output action: it is offered exactly
// when the row names a work and the pane may open a tab, and it opens the tab
// it says it opens.
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a bash row with a work id offers the output action, and the '
      'action opens that work in a tab', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(toolCallId: 'tc1', workId: 'w1'),
    ]);

    final action = find.byKey(const ValueKey('bash-output.tc1'));
    expect(action, findsOneWidget,
        reason: 'a shell row with a work id has output to show');

    await t.tap(action);
    await t.pump();

    final tabs = h.container.read(paneTabsProvider);
    final tab = tabs.tabs.firstWhere((x) => x.kind == PaneTabKind.bashOutput);
    expect(tab.id, 'bash.w1');
    expect(tab.workId, 'w1', reason: 'the pane joins on the work id');
    expect(tab.sessionId, 's1', reason: 'the pane reads that session');
    expect(tab.toolCallId, 'tc1');
    expect(tab.title, 'pnpm dev',
        reason: 'the tab names the command, not an empty summary');
    expect(tabs.activeId, 'bash.w1', reason: 'opening a tab activates it');
  });

  testWidgets('a bash row with no work id offers nothing', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), bashRow(toolCallId: 'tc1')]);
    expect(find.byKey(const ValueKey('bash-output.tc1')), findsNothing,
        reason: 'without a work id the pane could only say "no output"');
  });

  testWidgets('a read-only pane offers nothing, because it has no session to '
      'open a tab against', (t) async {
    phoneWindow(t);
    final h = await mountSession(t, readOnly: true);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(toolCallId: 'tc1', workId: 'w1'),
    ]);
    expect(find.byKey(const ValueKey('bash-output.tc1')), findsNothing);
  });

  testWidgets('a row that is not a shell call offers nothing, even when it '
      'carries a work id', (t) async {
    // The work id alone is not the condition: a file read has no background
    // output to show, and the family gate is the only thing saying so here.
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), readFileRow(workId: 'w2')]);
    expect(find.byKey(const ValueKey('bash-output.tc-read')), findsNothing);
  });

  testWidgets('opening the same work twice keeps one tab', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(toolCallId: 'tc1', workId: 'w1'),
    ]);
    await t.tap(find.byKey(const ValueKey('bash-output.tc1')));
    await t.pump();
    h.container.read(paneTabsProvider.notifier).open(const PaneTab(
        'bash.w1', PaneTabKind.bashOutput, 'pnpm dev',
        sessionId: 's1', workId: 'w1'));
    await t.pump();
    final bash = h.container
        .read(paneTabsProvider)
        .tabs
        .where((x) => x.kind == PaneTabKind.bashOutput);
    expect(bash.length, 1, reason: 'one tab per work, focused not stacked');
  });
}
