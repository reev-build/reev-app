import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The model editor's reasoning parameter mapping, on the save path.
///
/// The field starts empty whenever the model has no mapping of its own, and
/// the example hint under it is a hint, not content. An empty field therefore
/// means "this model has no mapping" and must save: the host deletes the key
/// on a null and the resolver defaults a missing map to `{}`, so nothing is
/// compiled and no field reaches the request body. Text that does not compile
/// is still refused, and that refusal is the second test here.
void main() {
  ProviderItem provider(ProviderModelMeta meta) => ProviderItem(
    id: 'p1',
    name: 'Mine',
    status: ProviderStatus.connected,
    models: const ['m1'],
    modelMeta: {'m1': meta},
  );

  Future<Map<String, Object?>?> openAndSave(
    WidgetTester t, {
    required ProviderModelMeta meta,
    String? typeMapping,
  }) async {
    final c = SettingsController.fixture();
    Map<String, Object?>? patch;
    c.providers = [provider(meta)];
    c.onModelConfigPatch = (p, m, written) async {
      patch = written;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.byTooltip('Edit model settings'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    // The mapping field lives under the editor's Advanced disclosure
    // (ModelEditorAdvanced.tsx), which is where he was when he pressed Save.
    await t.tap(find.byKey(const ValueKey('model-advanced-chevron')));
    await t.pumpAndSettle();
    if (typeMapping != null) {
      final fields = find.descendant(
        of: sheet,
        matching: find.byType(EditableText),
      );
      // id (read-only), display name, context window, max output, mapping
      await t.enterText(fields.at(4), typeMapping);
      await t.pump();
    }
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();
    return patch;
  }

  testWidgets('a model with levels and no mapping saves, and writes no mapping',
      (t) async {
    final patch = await openAndSave(
      t,
      meta: const ProviderModelMeta(
        contextWindow: 8000,
        reasoningLevels: ['low', 'high'],
        useRecommendedConfig: false,
      ),
    );
    expect(
      find.text('Reasoning parameter mapping is invalid'),
      findsNothing,
      reason: 'an empty mapping is not an invalid one',
    );
    expect(
      patch,
      isNotNull,
      reason: 'the save never reached the host: an empty mapping was refused',
    );
    expect(
      patch?['reasoningMapping'],
      isNull,
      reason: 'no mapping travels as null (delete), never as an empty string, '
          'which the resolver would try to compile',
    );
    expect(patch?.containsKey('reasoningLevels'), isTrue);
    expect(realException(t), isNull);
  });

  testWidgets('a mapping that does not compile is still refused', (t) async {
    final patch = await openAndSave(
      t,
      meta: const ProviderModelMeta(
        contextWindow: 8000,
        reasoningLevels: ['low', 'high'],
        useRecommendedConfig: false,
      ),
      typeMapping: '{"reasoning_effort": reasoningLevel',
    );
    expect(
      find.text('Reasoning parameter mapping is invalid'),
      findsOneWidget,
      reason: 'an unclosed expression must not be persisted',
    );
    expect(patch, isNull, reason: 'the sheet must not close on an invalid map');
    expect(realException(t), isNull);
  });

  testWidgets('a mapping that compiles is written as typed', (t) async {
    final patch = await openAndSave(
      t,
      meta: const ProviderModelMeta(
        contextWindow: 8000,
        reasoningLevels: ['low', 'high'],
        useRecommendedConfig: false,
      ),
      typeMapping: '{"reasoning_effort": reasoningLevel}',
    );
    expect(patch?['reasoningMapping'], '{"reasoning_effort": reasoningLevel}');
    expect(realException(t), isNull);
  });
}
