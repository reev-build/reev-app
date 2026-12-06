import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, Icons;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _p = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['m1'],
  modelMeta: {
    'm1': ProviderModelMeta(
      reasoningLevels: ['low', 'high'],
      reasoningMapping: '{"reasoning_effort": reasoningLevel}',
    ),
  },
);

Finder _inSheet(Finder f) =>
    find.descendant(of: find.byType(BottomSheet), matching: f);

/// Opens the model editor and expands the advanced section, where the
/// reference puts its capabilities group (ModelEditorAdvanced.tsx).
Future<ReevL10n> _openAdvanced(WidgetTester t, SettingsController c) async {
  final l = await ReevL10n.delegate.load(const Locale('en'));
  c.providers = const [_p];
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.modelProvider, controller: c),
    const Size(1200, 2400),
  );
  await t.tap(find.byIcon(Icons.tune).last);
  await t.pumpAndSettle();
  await t.tap(_inSheet(find.text(l.settingsModelProviderAdvancedConfig)));
  await t.pumpAndSettle();
  return l;
}

void main() {
  testWidgets('the three capabilities are declared and saved', (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    final l = await _openAdvanced(t, c);

    // Present, off by default: an undeclared capability is not assumed.
    expect(_inSheet(find.text(l.settingsModelProviderCapabilities)),
        findsOneWidget);
    await t.tap(_inSheet(
        find.text(l.settingsModelProviderSupportsJsonSchemaOutput)));
    await t.tap(_inSheet(
        find.text(l.settingsModelProviderSupportsNativeWebSearch)));
    await t.tap(_inSheet(
        find.text(l.settingsModelProviderSupportsMidConversationSystem)));
    await t.pumpAndSettle();

    await t.tap(_inSheet(find.text(l.settingsModelProviderSave)));
    await t.pumpAndSettle();

    expect(saved, isNotNull);
    expect(saved!.supportsJsonSchemaOutput, isTrue);
    expect(saved!.supportsNativeWebSearch, isTrue);
    expect(saved!.supportsMidConversationSystem, isTrue);
    expect(realException(t), isNull);
  });

  testWidgets('a capability that is off is saved off, not dropped', (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    final l = await _openAdvanced(t, c);
    await t.tap(_inSheet(find.text(l.settingsModelProviderSave)));
    await t.pumpAndSettle();
    expect(saved!.supportsJsonSchemaOutput, isFalse);
    expect(saved!.supportsNativeWebSearch, isFalse);
    expect(saved!.supportsMidConversationSystem, isFalse);
    expect(realException(t), isNull);
  });
}
