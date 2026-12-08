// A read-only session renders no composer at all
// (app/lib/screens/session_screen.dart:1031): a disabled field still says "you
// could type here if only", which is the dead control this screen keeps
// rejecting. The gate shipped without a test behind it, so this is the test.
//
// The composer only draws once the screen has a composer identity, so both
// cases set one - otherwise the read-only case would pass for the wrong reason,
// proving nothing about the gate.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

Future<SessionHarness> _mount(WidgetTester t, {bool readOnly = false}) async {
  phoneWindow(t);
  final h = await mountSession(t, readOnly: readOnly);
  h.container.read(activeComposerBaseProvider.notifier).state = (
    workspace: const WorkspaceKey('/w'),
    scope: const ComposerScope('mobile', 'host', null),
  );
  await t.pump();
  await t.pump();
  return h;
}

void main() {
  testWidgets('a read-only session has no composer', (t) async {
    await _mount(t, readOnly: true);
    expect(find.byType(ReevComposerView), findsNothing,
        reason: 'no composer widget, not a disabled one');
    expect(find.byType(TextField), findsNothing,
        reason: 'and no field that could take a keystroke');
  });

  testWidgets('a normal session has one, so the absence above means something',
      (t) async {
    await _mount(t);
    expect(find.byType(ReevComposerView), findsOneWidget);
  });
}
