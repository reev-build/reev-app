// Report row 33: Esc stopped the turn only while the composer had focus.
//
// Reference v4/SessionPane.tsx:5612-5631 installs a window-level keydown
// listener authorized by pane ownership (`allowEscapeStopOutsidePane` plus the
// pane in the event path), so Escape keeps stopping the turn after focus leaves
// the composer - a row's action, the permission dock's own field, a Tab through
// the timeline. v4/composer/escapeStop.ts:2-23 keeps it out of the way of
// dialogs and menus, which own Escape first.
//
// [ReevEscapeStopScope] is the pane-level binding; the composer's own binding
// stays the nearer one while its field has focus.
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';

import 'support/escape_harness.dart';

Widget _withSibling(Widget composer) => Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        composer,
        const TextField(key: Key('pane-sibling')),
      ],
    );

void main() {
  // Why the scope exists: without it a pane-level Escape reaches nothing,
  // because the only binding lives inside the composer subtree.
  testWidgets('without the scope a pane-level Esc reaches nothing',
      (tester) async {
    final h = EscapeHarness();
    await h.mount(tester, wrap: _withSibling);
    // A field the pane owns, the way the permission dock's free-text answer or
    // a tabbed-to row action takes focus while a turn runs.
    await tester.tap(find.byKey(const Key('pane-sibling')));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();

    expect(h.port.stops, isEmpty);
  });

  testWidgets('the scope stops the turn from anywhere in the pane',
      (tester) async {
    final h = EscapeHarness();
    await h.mount(
        tester,
        wrap: (composer) => ReevEscapeStopScope(
              composerKey: h.key,
              child: _withSibling(composer),
            ));
    await tester.tap(find.byKey(const Key('pane-sibling')));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();

    expect(h.port.stops, ['s1']);
  });

  testWidgets('the composer keeps stopping on its own Esc, once', (tester) async {
    final h = EscapeHarness();
    await h.mount(
        tester,
        wrap: (composer) => ReevEscapeStopScope(
              composerKey: h.key,
              child: composer,
            ));
    await tester.tap(find.byType(EditableText).first);
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();

    expect(h.port.stops, ['s1'],
        reason: 'the nearest binding stops once; the scope must not repeat it');
  });

  testWidgets('a dialog over the pane keeps Escape', (tester) async {
    final h = EscapeHarness();
    late BuildContext pane;
    await h.mount(
        tester,
        wrap: (composer) => ReevEscapeStopScope(
              composerKey: h.key,
              child: Builder(builder: (c) {
                pane = c;
                return composer;
              }),
            ));
    await tester.tap(find.byType(EditableText).first);
    await tester.pump();

    var closed = false;
    showDialog<void>(
      context: pane,
      builder: (c) => AlertDialog(
        title: const Text('dialog'),
        actions: [
          TextButton(onPressed: () => closed = true, child: const Text('ok')),
        ],
      ),
    );
    await tester.pumpAndSettle();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    // Flutter gives a dialog no default Escape binding, so the press lands in
    // the dialog's own focus scope and nothing else: the dialog stays open
    // (closed is still false) and, the point, the turn under it keeps running.
    expect(closed, isFalse);
    expect(h.port.stops, isEmpty,
        reason: 'a dialog owns Escape; the pane must not stop the turn under it');
  });

  testWidgets('an unanswered permission prompt switches the pane stop off',
      (tester) async {
    final h = EscapeHarness();
    await h.mount(
        tester,
        wrap: (composer) => ReevEscapeStopScope(
              composerKey: h.key,
              enabled: false,
              child: _withSibling(composer),
            ));
    await tester.tap(find.byKey(const Key('pane-sibling')));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();

    expect(h.port.stops, isEmpty,
        reason: 'the prompt owns Escape; the turn under it keeps running');
  });
}
