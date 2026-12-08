// Rows 125 + 126 wired into the real screen, not only into the package.
//
// The package test (packages/reev_session_pane/test/header_task_actions_test.dart)
// proves the header calls its host callbacks. That is not the same as the
// feature landing: a callback nobody passes is invisible on screen - the row-88
// lesson. So this mounts the real SessionScreen and presses the two controls.
//
// What it does NOT prove: the bytes on the wire. renameSession/setSessionFlag
// refuse a transport that cannot send commands, and this harness's
// CommandFrameTransport is not the WS transport, so the dialog's confirm would
// fail by design and prove nothing about the wiring. The commands these
// controls call are the same functions the sidebar sheet has always sent; no
// new command path was added. A wire assertion would need the fake-socket
// harness in workflow_run_cancel_wiring_test.dart.
//
// Reference (zai-org/ZCode): WorkspaceHeaderSections.tsx:583-600 puts
// the task actions behind the header's ellipsis; the title is the task's name,
// not a second workspace button (:468-560 keeps workspace facts in their own
// popover).
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:material_ui/material_ui.dart' hide Row;

import 'support/session_harness.dart';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  testWidgets('the header title opens the rename dialog', (t) async {
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), answerRow()]);

    await t.tap(find.byKey(const Key('hdr-title')));
    await t.pumpAndSettle();
    expect(
      find.byType(AlertDialog),
      findsOneWidget,
      reason: 'the title is the rename affordance',
    );
    expect(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(EditableText),
      ),
      findsOneWidget,
    );
    // Cancelling leaves the session alone: the title tap opened a dialog, not
    // the workspace pane.
    await t.tap(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(TextButton),
      ),
    );
    await t.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('the header more action reaches the task actions', (t) async {
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(), answerRow()]);

    await t.tap(find.byKey(const Key('hdr-more')));
    await t.pumpAndSettle();
    // The same sheet the sidebar row's long-press opens: rename, pin, archive,
    // mark unread, copy session id.
    expect(find.byKey(const ValueKey('taskctx.rename')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.pin')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.archive')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.markUnread')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.copySessionId')), findsOneWidget);
    // Row 105's two entries that have a destination in this app: the workspace
    // in the Files tab and the provider configuration. They ride the same sheet,
    // so the header gains them with the sidebar row.
    expect(find.byKey(const ValueKey('taskctx.fileManager')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.providerConfig')), findsOneWidget);
    // And the trajectory row, which lives in the same component the reference
    // renders from both doors (TaskActionMenuContent.tsx:210-222): a header menu
    // one row shorter than the sidebar's would be the row-88 lesson again.
    expect(find.byKey(const ValueKey('taskctx.modelTrajectory')), findsOneWidget);
  });
}
