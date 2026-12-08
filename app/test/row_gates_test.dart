// The gates on row actions, asserted rather than reasoned about.
//
// Two surfaces here. The edit gate is decided by a pure function over the raw
// rows, so it is tested directly: which row may carry the pencil. The plan
// card's action is a widget gate (read-only panes lose it), so it is tested by
// tapping the card in a real screen and looking for the tab it does or does not
// open.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

Map<String, Map<String, dynamic>> rows(List<Map<String, dynamic>> r) => {
      for (final row in r) '${row['rowId']}': row,
    };

Map<String, dynamic> userRow(
        {int rowId = 1,
        String origin = 'realUser',
        bool batch = false,
        String turnId = 't1'}) =>
    {
      'rowId': rowId,
      'kind': 'userInput',
      'text': 'hello $rowId',
      'origin': origin,
      'turnId': turnId,
      if (batch) 'botGroupBatch': true,
    };

Map<String, dynamic> assistantRow({int rowId = 2}) =>
    {'rowId': rowId, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1'};

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  group('the edit affordance may only appear on a row the host will accept', () {
    test('the newest user row wins', () {
      expect(
          editableUserRowIdIn(rows([userRow(rowId: 1), userRow(rowId: 4)])),
          '4');
    });

    test('a later assistant row does not move it', () {
      expect(
          editableUserRowIdIn(rows([userRow(rowId: 1), assistantRow(rowId: 9)])),
          '1',
          reason: 'the newest thing is not the newest thing the user wrote');
    });

    test('a background or goal user row is not editable', () {
      // The projection carries background and goal context as user rows.
      // Editing one would rewrite a turn the user never wrote.
      expect(
          editableUserRowIdIn(rows([
            userRow(rowId: 1),
            userRow(rowId: 7, origin: 'background'),
          ])),
          '1');
      expect(
          editableUserRowIdIn(rows([
            userRow(rowId: 1),
            userRow(rowId: 7, origin: 'goal'),
          ])),
          '1');
    });

    test('a bot-group batch row is refused, and so is nothing at all', () {
      expect(
          editableUserRowIdIn(rows([userRow(rowId: 1, batch: true)])), isNull);
      expect(editableUserRowIdIn(rows([assistantRow()])), isNull);
      expect(editableUserRowIdIn(const {}), isNull);
    });
  });

  group('the plan card action', () {
    testWidgets('opens the plan detail for the row it was tapped on', (t) async {
      phoneWindow(t);
      final h = await mountSession(t);
      await h.show(t, [turnHeaderRow(), userRow(), planRow()]);

      await t.tap(find.byKey(const ValueKey('tool.3')));
      await t.pump();

      final tabs = h.container.read(paneTabsProvider);
      final tab = tabs.tabs.firstWhere((x) => x.kind == PaneTabKind.plan);
      expect(tab.sessionId, 's1');
      expect(tab.toolCallId, '3');
      expect(tab.initialMarkdown, contains('ship it'));
      expect(tabs.activeId, tab.id);
    });

    testWidgets('opens nothing in a read-only pane', (t) async {
      phoneWindow(t);
      final h = await mountSession(t, readOnly: true);
      await h.show(t, [turnHeaderRow(), userRow(), planRow()]);

      await t.tap(find.byKey(const ValueKey('tool.3')));
      await t.pump();

      expect(
          h.container
              .read(paneTabsProvider)
              .tabs
              .where((x) => x.kind == PaneTabKind.plan),
          isEmpty,
          reason: 'a read-only pane has no session to open a tab against');
    });
  });
}
