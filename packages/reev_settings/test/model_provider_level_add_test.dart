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
    'm1': ProviderModelMeta(reasoningLevels: ['low', 'high']),
  },
);

/// Opens the model editor sheet and expands the reasoning-levels section.
/// Returns the strings the section renders, so the test never hard-codes a
/// translation.
Future<ReevL10n> _openLevels(
  WidgetTester t, {
  bool rtl = false,
  SettingsController? controller,
}) async {
  final l = await ReevL10n.delegate.load(Locale(rtl ? 'ar' : 'en'));
  final c = controller ?? SettingsController.fixture();
  c.providers = const [_p];
  await pumpAt(
    t,
    settingsApp(
      section: SettingsSectionId.modelProvider,
      controller: c,
      rtl: rtl,
    ),
    const Size(1200, 2400),
  );
  // The model row's edit button (the sidebar also carries a tune icon).
  await t.tap(find.byIcon(Icons.tune).last);
  await t.pumpAndSettle();
  final expander = find.descendant(
    of: find.byType(BottomSheet),
    matching: find.text(l.settingsModelProviderReasoningLevelsOrdered),
  );
  await t.tap(expander.first);
  await t.pumpAndSettle();
  return l;
}

Finder get _input => find.byKey(const ValueKey('reasoning-level-input'));

Finder _addLabel(ReevL10n l) => find.descendant(
      of: find.byType(BottomSheet),
      matching: find.text(l.settingsModelProviderReasoningLevelAdd),
    );

void main() {
  for (final rtl in [false, true]) {
    final lang = rtl ? 'ar' : 'en';

    testWidgets('$lang: one add control, inline field adds a level',
        (t) async {
      final l = await _openLevels(t, rtl: rtl);
      // A single add control: the label appears once, with no field beside it.
      expect(_addLabel(l), findsOneWidget);
      expect(_input, findsNothing);

      await t.tap(_addLabel(l));
      await t.pumpAndSettle();
      expect(_input, findsOneWidget);

      await t.enterText(_input, 'medium');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();

      expect(find.text('medium'), findsOneWidget);
      expect(_input, findsNothing);
      expect(_addLabel(l), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('$lang: duplicate and empty add nothing', (t) async {
      final l = await _openLevels(t, rtl: rtl);

      await t.tap(_addLabel(l));
      await t.pumpAndSettle();
      await t.enterText(_input, 'low');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();
      expect(find.text('low'), findsOneWidget);
      expect(find.text('high'), findsOneWidget);

      // Empty commit adds nothing and closes the field.
      await t.tap(_addLabel(l));
      await t.pumpAndSettle();
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();
      expect(_input, findsNothing);
      expect(find.text('low'), findsOneWidget);
      expect(find.text('high'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('$lang: blur commits the typed level', (t) async {
      final l = await _openLevels(t, rtl: rtl);

      await t.tap(_addLabel(l));
      await t.pumpAndSettle();
      await t.enterText(_input, 'medium');
      // Move focus to the mapping field; the level field loses focus.
      await t.tap(
        find.descendant(
          of: find.byType(BottomSheet),
          matching: find.byType(EditableText),
        ).last,
      );
      await t.pumpAndSettle();

      expect(find.text('medium'), findsOneWidget);
      expect(_input, findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('$lang: save is refused while the mapping is blank', (t) async {
      final c = SettingsController.fixture();
      ProviderModelMeta? saved;
      c.onModelMetaSave = (p, m, meta) async {
        saved = meta;
        return null;
      };
      final l = await _openLevels(t, rtl: rtl, controller: c);

      // Levels exist (low, high) but the mapping field is empty.
      await t.tap(
        find.descendant(
          of: find.byType(BottomSheet),
          matching: find.text(l.settingsModelProviderSave),
        ),
      );
      await t.pumpAndSettle();
      expect(saved, isNull);
      expect(find.byType(BottomSheet), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(BottomSheet),
          matching: find.text(
            l.settingsModelProviderModelMetadataInvalidReasoningLevelMap,
          ),
        ),
        findsOneWidget,
      );

      // Filling the mapping lets the same save through.
      final fields = find.descendant(
        of: find.byType(BottomSheet),
        matching: find.byType(EditableText),
      );
      await t.enterText(fields.last, '{"reasoning_effort":"low"}');
      await t.tap(
        find.descendant(
          of: find.byType(BottomSheet),
          matching: find.text(l.settingsModelProviderSave),
        ),
      );
      await t.pumpAndSettle();
      expect(find.byType(BottomSheet), findsNothing);
      expect(saved?.reasoningMapping, '{"reasoning_effort":"low"}');
      expect(realException(t), isNull);
    });

  testWidgets('a tap outside the editor does not discard the edit', (t) async {
    final c = SettingsController.fixture();
    ProviderModelMeta? saved;
    c.onModelMetaSave = (p, m, meta) async {
      saved = meta;
      return null;
    };
    await _openLevels(t, controller: c);
    await t.tapAt(const Offset(10, 10));
    await t.pumpAndSettle();
    expect(find.byType(BottomSheet), findsOneWidget);
    expect(saved, isNull);
    expect(realException(t), isNull);
  });
  }
}
