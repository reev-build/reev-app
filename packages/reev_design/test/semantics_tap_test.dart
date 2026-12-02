import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Custom controls that use Semantics(excludeSemantics: true) must expose an
/// explicit tap action, or accessibility services see them as not clickable.
void main() {
  testWidgets('composer attach and send expose tap actions', (t) async {
    final h = t.ensureSemantics();
    final c = ReevComposerController()..text = 'hi';
    var attached = 0, sent = 0;
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevComposer(
              controller: c,
              hint: 'Message',
              sendLabel: 'Send',
              stopLabel: 'Stop',
              attachLabel: 'Attach',
              onSend: () => sent++,
              onAttach: () => attached++,
            ),
          ),
        ),
      ),
    );
    await t.pump();
    for (final label in ['Attach', 'Send']) {
      final n = t.getSemantics(find.bySemanticsLabel(label));
      expect(
        n.getSemanticsData().hasAction(SemanticsAction.tap),
        isTrue,
        reason: label,
      );
    }
    t.semantics.tap(find.semantics.byLabel('Attach'));
    t.semantics.tap(find.semantics.byLabel('Send'));
    expect(attached, 1);
    expect(sent, 1);
    h.dispose();
  });
}
