// Report row 34: Esc while the "+" menu is open stopped the running turn and
// left the menu open.
//
// The reference gives menus and dialogs Escape before the stop path: v4/
// composer/escapeStop.ts:2-23 makes the pane's window listener stand down when
// the event was already handled or a dialog is in the composed path, and
// SessionPane.tsx:5622-5624 keeps that listener in the bubble phase. Ours had
// no such notion: the "+" menu is an OverlayEntry, not a route, so nothing in
// the key path could see that it owned the press.
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/escape_harness.dart';

void main() {
  testWidgets('Esc with the "+" menu open dismisses the menu and does not stop '
      'the turn', (tester) async {
    final h = EscapeHarness();
    await h.mount(tester);
    // A user with the keyboard in the field who opens "+": focus stays in the
    // composer, which is the state the field's own binding sees.
    await tester.tap(find.byType(EditableText).first);
    await tester.pump();
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    expect(find.text('Add'), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    await tester.pump();

    expect(find.text('Add'), findsNothing, reason: 'the menu owns Escape');
    expect(h.port.stops, isEmpty,
        reason: 'closing a menu is not stopping a turn');
  });

  testWidgets('a second Esc, with the menu gone, stops the turn', (tester) async {
    final h = EscapeHarness();
    await h.mount(tester);
    await tester.tap(find.byType(EditableText).first);
    await tester.pump();
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    await tester.pump();
    expect(h.port.stops, isEmpty);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    expect(h.port.stops, ['s1'],
        reason: 'the menu took only its own press, not the next one');
  });
}
