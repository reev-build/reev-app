import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';

import 'action_menu_test.dart' show H;

/// The "+" ADD menu builds its plugin/file rows lazily past the cap: a
/// catalog of thousands must not lay out a row per entry.
void main() {
  testWidgets('ADD menu with 2000 plugins builds a screen of rows',
      (tester) async {
    final h = H(
      mentions: MentionCatalog(plugins: [
        for (var i = 0; i < 2000; i++)
          MentionEntry('p$i@mk', 'plugin$i', description: 'd$i'),
      ]),
    );
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    await tester.pump();
    final built = find.byIcon(Icons.extension_outlined).evaluate().length;
    expect(built, lessThan(40), reason: '$built plugin rows built for 2000');
    expect(find.text('plugin0'), findsOneWidget);
    expect(find.text('plugin1999'), findsNothing);
  });

  testWidgets('ADD menu with 2 plugins builds both (content-sized)',
      (tester) async {
    final h = H(
      mentions: const MentionCatalog(plugins: [
        MentionEntry('p1@mk', 'plugin1', description: 'd1'),
        MentionEntry('p2@mk', 'plugin2', description: 'd2'),
      ]),
    );
    await h.mount(tester);
    await tester.tap(find.bySemanticsLabel('Attach'));
    await tester.pump();
    await tester.pump();
    expect(find.text('plugin1'), findsOneWidget);
    expect(find.text('plugin2'), findsOneWidget);
  });
}
