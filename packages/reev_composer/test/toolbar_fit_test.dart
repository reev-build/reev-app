// The composer row's collapse ladder.
//
// Reference: useComposerToolbarFit.ts collapses in a fixed order - Computer,
// mode, Plan, then the think control's *text* - and only after that does the
// model give anything up, because the model name is what tells the user which
// model they are on. Its own comment says the re-measure exists so that "when
// only that much is missing, keep the full model name".
//
// Ours has no Computer, mode or Plan control in this row, so the ladder here
// is: the effort control's word first, then the model name as the last resort.
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_composer/src/lucide_brain.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'view_test.dart' show H;

const _catalog = ModelCatalog([
  ProviderOption('deepseek', 'DeepSeek'),
], [
  ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
      thoughtLevels: ['low', 'medium', 'high'],
      thoughtValues: ['low', 'medium', 'high'],
      defaultThought: 'medium'),
]);

const _longCatalog = ModelCatalog([
  ProviderOption('deepseek', 'DeepSeek'),
], [
  ModelOption('deepseek', 'deepseek-reasoner-preview-2026-01',
      'deepseek-reasoner-preview-2026-01',
      thoughtLevels: ['low', 'high'],
      thoughtValues: ['low', 'high'],
      defaultThought: 'high'),
]);

/// Whether the paragraph drawing [text] had to cut it.
bool _cut(WidgetTester t, String text) {
  for (final e in find.byType(RichText).evaluate()) {
    final rp = e.renderObject as RenderParagraph;
    if (rp.text.toPlainText() == text) return rp.didExceedMaxLines;
  }
  fail('no paragraph for "$text"');
}

Future<H> _mount(WidgetTester t, {required double width, ModelCatalog catalog = _catalog}) async {
  final h = H(models: catalog);
  await h.mount(t, width: width, delegates: const [ReevL10n.delegate]);
  return h;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a wide row keeps both words', (t) async {
    await _mount(t, width: 430);
    expect(find.text('deepseek-v3.2'), findsOneWidget);
    expect(find.text('High'), findsWidgets);
    expect(find.byType(LucideBrainIcon), findsNothing);
    expect(_cut(t, 'deepseek-v3.2'), isFalse);
  });

  testWidgets('a narrow row drops the effort word and keeps the model name',
      (t) async {
    await _mount(t, width: 320);
    // The word is gone, replaced by the control's glyph.
    expect(find.text('High'), findsNothing);
    expect(find.byType(LucideBrainIcon), findsOneWidget);
    // The name is whole - this is the case the old rule got wrong, where the
    // effort pill kept its word and the name was cut to "deeps...".
    expect(find.text('deepseek-v3.2'), findsOneWidget);
    expect(_cut(t, 'deepseek-v3.2'), isFalse);
  });

  testWidgets('the model name is cut only when even the glyph is not enough',
      (t) async {
    await _mount(t, width: 320, catalog: _longCatalog);
    // Effort still gave up its word first.
    expect(find.byType(LucideBrainIcon), findsOneWidget);
    // And only then the name, rather than overflowing the row.
    expect(_cut(t, 'deepseek-reasoner-preview-2026-01'), isTrue);
    expect(t.takeException(), isNull);
  });
}
