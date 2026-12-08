import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';

import 'view_test.dart' as vt;

/// A model with a single thinking level has nothing to switch (report row 39).
/// The reference draws a fixed label with no chevron and no menu:
/// ThoughtLevelCycleControl.tsx:112-125 @82a618d4
/// `const isFixedThoughtLevel = entries.length === 1 && currentValueIsValid`,
/// and :214-243 returns a plain span for it. Ours kept a Select whose one row
/// could change nothing.
const single = ModelCatalog(
  [ProviderOption('zai', 'Z.ai')],
  [ModelOption('zai', 'glm', 'GLM-4.6', thoughtLevels: ['High'])],
);

const many = ModelCatalog(
  [ProviderOption('zai', 'Z.ai')],
  [ModelOption('zai', 'glm', 'GLM-4.6', thoughtLevels: ['Off', 'Low', 'High'])],
);

void main() {
  test('a fresh single-level model resolves to its only level', () {
    // The fixed branch needs a real selection: without one the pill would be
    // the "choose a level" trigger and this row would not apply at all.
    expect(resolveSelection(single, null)?.thoughtIndex, 0);
    expect(resolveSelection(many, null)?.thoughtIndex, 2);
  });

  testWidgets('one level: the pill is a label, not a menu', (t) async {
    final h = vt.H(models: single);
    await h.mount(t);
    // The menu is the trigger's tooltip; the fixed label has none. The one
    // chevron left on the row belongs to the model pill, so the count is
    // asserted rather than its absence.
    expect(find.byTooltip('Thinking'), findsNothing);
    expect(find.byType(PopupMenuButton<int?>), findsNothing);
    expect(find.byIcon(Icons.expand_more), findsOneWidget);
    expect(find.text('High'), findsOneWidget);
  });

  testWidgets('several levels: the menu is still there', (t) async {
    final h = vt.H(models: many);
    await h.mount(t);
    expect(find.byTooltip('Thinking'), findsOneWidget);
    expect(find.text('High'), findsOneWidget);
  });
}
