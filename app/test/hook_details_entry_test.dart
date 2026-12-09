// The reply's hook details, wired end to end: the app's row builder hands the
// row its turn's hook rows plus the turn id, and the entry draws only for a
// turn that actually ran a hook (ConversationHookDetailsAction takes exactly
// rows + turnId, ConversationRowView.tsx:1547).
//
// The reference draws no hook row in the transcript, so the entry is the only
// way a user reaches them - which makes "does the app pass the rows" the thing
// worth asserting here, not the package's own rendering.
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

Row hookRow({String turnId = 't1', int rowId = 5}) => {
      'rowId': rowId,
      'kind': 'hookInvocation',
      'turnId': turnId,
      'hookEventName': 'PreToolUse',
      'hookCount': 1,
      'state': 'completed',
      'executions': [
        {
          'hookRunId': 'r1',
          'hookIndex': 0,
          'didExecute': true,
          'state': 'completed',
          'outcome': 'success',
          'durationMs': 120,
          'displayName': 'format check',
          'sourceKind': 'project',
        },
      ],
    };

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a turn with a hook draws the entry, and it opens the list',
      (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), answerRow(), hookRow()]);
    await t.pumpAndSettle();
    final trigger = find.byKey(const ValueKey('hook-details-trigger-t1'));
    expect(trigger, findsOneWidget,
        reason: 'the host handed the row its turn\'s hook rows');
    await t.tap(trigger);
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('hook-details-content-t1')),
        findsOneWidget);
    expect(find.text('PreToolUse'), findsOneWidget);
  });

  testWidgets('a turn with no hooks draws no entry', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), answerRow()]);
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('hook-details-trigger-t1')), findsNothing,
        reason: 'nothing ran, so there is nothing to open');
  });
}
