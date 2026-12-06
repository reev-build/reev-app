import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, Icons;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_settings/src/sections/reasoning_map.dart';

import 'harness.dart';

/// A model with levels and a mapping that compiles, so Save is reachable.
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

Future<ReevL10n> _open(WidgetTester t, SettingsController c) async {
  final l = await ReevL10n.delegate.load(const Locale('en'));
  c.providers = const [_p];
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.modelProvider, controller: c),
    const Size(1200, 2400),
  );
  await t.tap(find.byIcon(Icons.tune).last);
  await t.pumpAndSettle();
  return l;
}

Future<void> _save(WidgetTester t, ReevL10n l) async {
  await t.tap(_inSheet(find.text(l.settingsModelProviderSave)));
  await t.pumpAndSettle();
}

void main() {
  group('reasoningMapProblem', () {
    test('accepts the maps the engine compiles', () {
      // The first two are the engine's own fixtures (e2e.rs, selection_completion.rs).
      expect(reasoningMapProblem('{"reasoning_effort": reasoningLevel}'), isNull);
      expect(
        reasoningMapProblem(
            '{"thinking": {"type": "enabled", "budget_tokens": 32000}}'),
        isNull,
      );
      expect(reasoningMapProblem('{}'), isNull);
      expect(
        reasoningMapProblem("{'reasoning': {'effort': reasoningLevel}}"),
        isNull,
      );
      expect(
        reasoningMapProblem(
            'reasoningLevel == "low" ? {"reasoning_effort": "low"} : {"reasoning_effort": "high"}'),
        isNull,
      );
    });

    test('refuses what the compiler would refuse', () {
      expect(reasoningMapProblem(''), 'empty');
      expect(reasoningMapProblem('   '), 'empty');
      // The reference's own failing case (modelConfigContract.test.ts).
      expect(reasoningMapProblem('{'), 'unclosed "}"');
      expect(reasoningMapProblem('{"a": "b}'), 'unterminated string');
      expect(reasoningMapProblem('{"a": 1}}'), 'unbalanced "}" at 8');
      expect(reasoningMapProblem('[1, 2'), 'unclosed "]"');
      // A bare variable is a string, not the object patch the request body
      // takes, so it cannot compile into one.
      expect(reasoningMapProblem('reasoningLevel'), 'no object patch');
    });
  });

  testWidgets('text input cannot be switched off', (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    final l = await _open(t, c);

    // Both text rows are facts, not choices: input and output each carry the
    // lock, and neither can be tapped off.
    expect(_inSheet(find.byIcon(Icons.lock_outline)), findsNWidgets(2));
    // "Text" also labels the read-only output row, so tap the input chip.
    await t.tap(_inSheet(find.text(l.settingsModelProviderModalityText)).first);
    await t.pumpAndSettle();
    await _save(t, l);

    expect(saved, isNotNull);
    expect(saved!.inputModalities, contains('text'));
    expect(realException(t), isNull);
  });

  testWidgets('image can be declared beside text and stays declared', (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    final l = await _open(t, c);

    await t.tap(_inSheet(find.text(l.settingsModelProviderModalityImage)));
    await t.pumpAndSettle();
    await _save(t, l);

    expect(saved!.inputModalities, containsAll(<String>['text', 'image']));
    expect(realException(t), isNull);
  });

  testWidgets('a map that cannot compile is refused before it is saved',
      (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    final l = await _open(t, c);
    await t.tap(_inSheet(find.text(l.settingsModelProviderAdvancedConfig)));
    await t.pumpAndSettle();

    final mapping = _inSheet(find.byType(EditableText)).last;
    await t.enterText(mapping, '{"reasoning_effort": reasoningLevel');
    await _save(t, l);

    expect(saved, isNull);
    expect(find.byType(BottomSheet), findsOneWidget);
    expect(
      _inSheet(
          find.text(l.settingsModelProviderModelMetadataInvalidReasoningLevelMap)),
      findsOneWidget,
    );

    // The same field, closed, lets the save through.
    await t.enterText(mapping, '{"reasoning_effort": reasoningLevel}');
    await _save(t, l);
    expect(saved?.reasoningMapping, '{"reasoning_effort": reasoningLevel}');
    expect(realException(t), isNull);
  });
}
