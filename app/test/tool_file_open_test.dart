// A tool row that names a file is one of the two entry points into the
// workspace pane (the other is a subagent row, which already opens a child
// tab). Tapped in a real session, the row must open the file's code tab and
// nothing else: no tab in a read-only pane, and no tab when a relative path has
// no workspace root to join to.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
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

  testWidgets('a Read row opens its file in the workspace pane', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), readFileRow()]);

    await t.tap(find.byKey(const ValueKey('tool.openFile.3')));
    await t.pump();

    final tabs = h.container.read(paneTabsProvider);
    final tab = tabs.tabs.firstWhere((x) => x.kind == PaneTabKind.code);
    expect(tab.path, '/w/a.txt');
    expect(tabs.activeId, tab.id,
        reason: 'opening a file must land the pane on it, not add a tab behind '
            'the one already in front');
  });

  testWidgets('a read-only pane opens nothing', (t) async {
    phoneWindow(t);
    final h = await mountSession(t, readOnly: true);
    await h.show(t, [turnHeaderRow(), userRow(), readFileRow()]);

    expect(find.byKey(const ValueKey('tool.openFile.3')), findsNothing,
        reason: 'a read-only pane offers no file action at all, so there is '
            'nothing to tap and nothing to open');

    expect(
        h.container
            .read(paneTabsProvider)
            .tabs
            .where((x) => x.kind == PaneTabKind.code),
        isEmpty,
        reason: 'a child tab has no workspace of its own to open a file from');
  });

  testWidgets('a relative path with no workspace root opens nothing', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      {
        'rowId': 4,
        'kind': 'toolCall',
        'toolCallId': 'tc-rel',
        'toolName': 'Read',
        'status': 'complete',
        'input': {'file_path': 'lib/a.dart'},
        'turnId': 't1',
      },
    ]);

    await t.tap(find.byKey(const ValueKey('tool.openFile.4')));
    await t.pump();

    expect(
        h.container
            .read(paneTabsProvider)
            .tabs
            .where((x) => x.kind == PaneTabKind.code),
        isEmpty,
        reason: 'the pane takes an absolute path; a relative one with nothing '
            'to join to would open a tab that can only fail');
  });
}
