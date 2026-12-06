import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, Switch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Smart configuration in the model editor: the recommendation comes from the
/// host, the switch says whether it is applied, and only the fields the user
/// touched are written.
void main() {
  ProviderItem provider() => const ProviderItem(
    id: 'p1',
    name: 'Mine',
    status: ProviderStatus.connected,
    models: ['m1'],
    modelMeta: {
      'm1': ProviderModelMeta(
        contextWindow: 8000,
        useRecommendedConfig: true,
        inherited: ProviderModelMeta(
          contextWindow: 200000,
          maxOutputTokens: 8192,
        ),
      ),
    },
  );

  testWidgets(
      'an untouched field follows the recommendation and only the touched one is written',
      (t) async {
    final c = SettingsController.fixture();
    Map<String, Object?>? written;
    c.providers = [provider()];
    c.onModelConfigPatch = (p, m, patch) async {
      written = patch;
      return null;
    };
    c.onModelResolveConfig = (p, m) async => const ProviderModelResolution(
          inherited: ProviderModelMeta(
            contextWindow: 200000,
            maxOutputTokens: 8192,
          ),
          useRecommendedConfig: true,
        );
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.byTooltip('Edit model settings'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    final fields = find.descendant(of: sheet, matching: find.byType(EditableText));

    // The switch is there and on, and the untouched context window shows the
    // recommendation rather than the value stored last time.
    final sw = find.byKey(const ValueKey('smart-config-switch'));
    expect(sw, findsOneWidget);
    expect(t.widget<Switch>(sw).value, isTrue);
    expect(
      t.widget<EditableText>(fields.at(2)).controller.text,
      '200000',
      reason: 'an untouched field follows the recommendation',
    );

    // One field by hand.
    await t.enterText(fields.at(2), '4096');
    await t.pump();
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();

    expect(written?['useRecommendedConfig'], isTrue);
    expect(written?['contextWindow'], 4096, reason: 'the field he touched');
    expect(
      written?.containsKey('maxOutputTokens'),
      isFalse,
      reason: 'a field he never touched must not be frozen by the save',
    );
    expect(realException(t), isNull);
  });

  testWidgets('the switch does not report a value before the host answers',
      (t) async {
    final c = SettingsController.fixture();
    final pending = Completer<ProviderModelResolution?>();
    c.providers = [provider()];
    c.onModelResolveConfig = (p, m) => pending.future;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.byTooltip('Edit model settings'));
    // The spinner animates for as long as the round trip is out, so this cannot
    // settle; advance the sheet animation by hand instead.
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final sw = find.byKey(const ValueKey('smart-config-switch'));
    expect(sw, findsOneWidget);
    expect(
      t.widget<Switch>(sw).onChanged,
      isNull,
      reason: 'a switch that reports a value before the host answered is the defect',
    );
    pending.complete(
      const ProviderModelResolution(
        inherited: ProviderModelMeta(contextWindow: 200000),
        useRecommendedConfig: true,
      ),
    );
    await t.pumpAndSettle();
    expect(t.widget<Switch>(sw).onChanged, isNotNull);
    expect(realException(t), isNull);
  });
}
