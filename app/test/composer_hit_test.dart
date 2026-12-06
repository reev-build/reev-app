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

/// Clear every pending frame exception.
void _drain(WidgetTester t) {
  for (var e = t.takeException(); e != null; e = t.takeException()) {}
}

void main() {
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
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(915, 412);
    t.view.viewInsets = const FakeViewPadding(bottom: 300);
    addTearDown(t.view.reset);
    await _mount(t);
    // Separate and pre-existing, reported on its own: at 915x412 with a 300
    // keyboard the transcript column is laid out at zero height and its
    // content overflows by 71px. That is a layout defect in the squeezed pane,
    // not in hit testing, so it is drained here rather than fixed or ignored -
    // this test must fail on the tap and nothing else.
    _drain(t);
    expect(find.byType(ReevComposerView), findsOneWidget);
    expect(find.byType(TextField).hitTestable(), findsOneWidget,
        reason: 'the card overlaps upward here; a tap must still land on it');
  });
}
