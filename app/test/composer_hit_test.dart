// The composer takes a tap.
//
// Ahmed, 40f26816: "the composer freezes after the first message is sent, and
// even after the reply arrives it stays completely frozen". The composer's own
// state machine was ruled out first - a send on a fresh session returns the
// flow to idle and the bound is cancelled on both paths - so the question left
// was whether a tap reaches the composer at all.
//
// It does not. The block is wrapped in _ComposerFit (session_screen.dart), a
// RenderBox with a child that lays the child out at an offset and then never
// overrides hitTestChildren. RenderBox's own hitTestChildren returns false, so
// the whole card - field, send circle, attach, model pickers - is painted and
// unreachable, in every layout and from the first frame. Nothing in it can be
// focused by tapping, so once the keyboard goes down nothing brings it back,
// while a session that still has focus keeps typing. That is the freeze.
//
// The tests below are the ones that fail without the fix: the field is
// hit-testable, a tap focuses it, the send control is hit-testable, and the
// landscape layout - the one that paints the card above its box - behaves the
// same as portrait.
import 'package:flutter_riverpod/flutter_riverpod.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

import 'support/session_harness.dart';

/// Mount the session screen with a live composer.
///
/// The shared harness deliberately leaves the composer's identity unset - most
/// of its callers act on rows - and the screen draws no composer without one.
Future<SessionHarness> _mount(WidgetTester t) async {
  final h = await mountSession(t);
  h.container.read(activeComposerBaseProvider.notifier).state = (
    workspace: const WorkspaceKey('/w'),
    scope: const ComposerScope('mobile', 'host', null),
  );
  await t.pump();
  await t.pump();
  return h;
}

/// 915x412 with [keyboard] taken by the keyboard.
void _landscape(WidgetTester t, int keyboard) {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(915, 412);
  t.view.viewInsets = FakeViewPadding(bottom: keyboard.toDouble());
  addTearDown(t.view.reset);
}

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('the field takes a tap', (t) async {
    await _mount(t);
    expect(find.byType(ReevComposerView), findsOneWidget,
        reason: 'the composer must be on screen for this to mean anything');
    expect(find.byType(TextField).hitTestable(), findsOneWidget,
        reason: 'a tap on the field has to reach it, or the composer is a '
            'picture of a composer');
  });

  testWidgets('a tap on the field focuses it', (t) async {
    await _mount(t);
    await t.tap(find.byType(TextField));
    await t.pump();
    final editable = t.widget<EditableText>(find.byType(EditableText));
    expect(editable.focusNode.hasFocus, isTrue,
        reason: 'tapping the field is how a user gets the keyboard back after '
            'a turn');
  });

  testWidgets('the send control takes a tap', (t) async {
    await _mount(t);
    expect(find.byIcon(Icons.arrow_upward).hitTestable(), findsOneWidget,
        reason: 'the send circle is inside the same dead subtree as the field');
  });

  testWidgets('with the keyboard up in landscape the field still takes a tap',
      (t) async {
    // 915x412 with 300 of keyboard: the layout that paints the card above its
    // own box, so hit testing has to follow the child's offset, not the box.
    // The body is 112 and the card alone is 113, so the transcript is handed a
    // zero-height slot - the case that used to overflow the empty state.
    _landscape(t, 300);
    await _mount(t);
    expect(find.byType(ReevComposerView), findsOneWidget);
    expect(find.byType(TextField).hitTestable(), findsOneWidget,
        reason: 'the card overlaps upward here; a tap must still land on it');
    expect(t.takeException(), isNull,
        reason: 'a zero-height transcript must clip and scroll, not overflow');
  });

  testWidgets('the transcript keeps the room the pane leaves it', (t) async {
    // 412 - 250 leaves the body 162: the composer takes its natural 143.4 and
    // the transcript gets 18.6, which is shorter than the empty state it has to
    // draw. A real height, and no overflow.
    _landscape(t, 250);
    await _mount(t);
    final timeline = t.getSize(find.byType(TimelineView));
    expect(timeline.height, greaterThan(0),
        reason: 'the transcript must keep a real height when the pane has room');
    final composer = t.getSize(find.byType(ReevComposerView));
    final timelineTop = t.getTopLeft(find.byType(TimelineView)).dy;
    final composerTop = t.getTopLeft(find.byType(ReevComposerView)).dy;
    expect(composerTop, greaterThanOrEqualTo(timelineTop + timeline.height - 0.01),
        reason: 'the card sits below the transcript, never over it');
    expect(composer.height, greaterThan(0));
    expect(t.takeException(), isNull,
        reason: 'the empty state is taller than this slot and must scroll');
  });
}
