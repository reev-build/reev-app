import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, IconButton, Icons;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _mapping = '{"reasoning_effort":"low"}';

const _two = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['m1'],
  modelMeta: {
    'm1': ProviderModelMeta(
      reasoningLevels: ['low', 'high'],
      reasoningMapping: _mapping,
    ),
  },
);

const _one = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['m1'],
  modelMeta: {
    'm1': ProviderModelMeta(
      reasoningLevels: ['low'],
      reasoningMapping: _mapping,
    ),
  },
);

/// Opens the model editor sheet and expands the reasoning-levels section.
/// Returns the strings the section renders, so the test never hard-codes a
/// translation.
Future<ReevL10n> _openLevels(
  WidgetTester t, {
  bool rtl = false,
  SettingsController? controller,
  ProviderItem item = _two,
}) async {
  final l = await ReevL10n.delegate.load(Locale(rtl ? 'ar' : 'en'));
  final c = controller ?? SettingsController.fixture();
  c.providers = [item];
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

Finder _level(String value) => find.descendant(
      of: find.byType(BottomSheet),
      matching: find.text(value),
    );

Finder _deleteButton(ReevL10n l) => find.descendant(
      of: find.byType(BottomSheet),
      matching: find.byWidgetPredicate(
        (w) =>
            w is IconButton &&
            w.tooltip == l.settingsModelProviderReasoningLevelDelete,
      ),
    );

Finder _saveButton(ReevL10n l) => find.descendant(
      of: find.byType(BottomSheet),
      matching: find.text(l.settingsModelProviderSave),
    );

/// True when [a] sits earlier than [b] in the reading order of the row.
bool _before(WidgetTester t, Finder a, Finder b, bool rtl) => rtl
    ? t.getTopLeft(a).dx > t.getTopLeft(b).dx
    : t.getTopLeft(a).dx < t.getTopLeft(b).dx;

Future<void> _open(WidgetTester t, String value) async {
  await t.tap(_level(value).first);
  await t.pumpAndSettle();
}

void main() {
  for (final rtl in [false, true]) {
    final lang = rtl ? 'ar' : 'en';

    testWidgets('$lang: a level renames in place and keeps its slot',
        (t) async {
      final c = SettingsController.fixture();
      ProviderModelMeta? saved;
      c.onModelMetaSave = (p, m, meta) async {
        saved = meta;
        return null;
      };
      final l = await _openLevels(t, rtl: rtl, controller: c);

      expect(_input, findsNothing);
      await _open(t, 'low');
      expect(_input, findsOneWidget);
      expect(
        t
            .widget<EditableText>(
              find.descendant(of: _input, matching: find.byType(EditableText)),
            )
            .controller
            .text,
        'low',
      );

      await t.enterText(_input, 'minimal');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();

      expect(_input, findsNothing);
      expect(_level('minimal'), findsOneWidget);
      expect(_level('low'), findsNothing);
      expect(_level('high'), findsOneWidget);
      // The rename keeps the level's slot: minimal still sits before high.
      expect(_before(t, _level('minimal'), _level('high'), rtl), isTrue);

      await t.tap(_saveButton(l));
      await t.pumpAndSettle();
      expect(saved?.reasoningLevels, equals(['minimal', 'high']));
      expect(realException(t), isNull);
    });

    testWidgets('$lang: opening a level and blurring it unchanged is not an edit',
        (t) async {
      final c = SettingsController.fixture();
      ProviderModelMeta? saved;
      c.onModelMetaSave = (p, m, meta) async {
        saved = meta;
        return null;
      };
      final l = await _openLevels(t, rtl: rtl, controller: c);

      await _open(t, 'low');
      expect(_input, findsOneWidget);
      // Blur without typing: the mapping field takes focus.
      await t.tap(
        find
            .descendant(
              of: find.byType(BottomSheet),
              matching: find.byType(EditableText),
            )
            .last,
      );
      await t.pumpAndSettle();

      expect(_input, findsNothing);
      expect(_level('low'), findsOneWidget);
      expect(_level('high'), findsOneWidget);
      expect(_before(t, _level('low'), _level('high'), rtl), isTrue);

      await t.tap(_saveButton(l));
      await t.pumpAndSettle();
      expect(saved?.reasoningLevels, equals(['low', 'high']));
      expect(realException(t), isNull);
    });

    testWidgets('$lang: renaming onto an existing level changes nothing',
        (t) async {
      await _openLevels(t, rtl: rtl);

      await _open(t, 'low');
      await t.enterText(_input, 'high');
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();

      expect(_input, findsNothing);
      expect(_level('low'), findsOneWidget);
      expect(_level('high'), findsOneWidget);
      expect(_before(t, _level('low'), _level('high'), rtl), isTrue);
      expect(realException(t), isNull);
    });

    testWidgets('$lang: the last level cannot be deleted', (t) async {
      final l = await _openLevels(t, rtl: rtl, item: _one);

      final button = _deleteButton(l);
      expect(button, findsOneWidget);
      expect(t.widget<IconButton>(button).onPressed, isNull);

      await t.tap(button, warnIfMissed: false);
      await t.pumpAndSettle();
      expect(_level('low'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('$lang: dragging a level onto another moves it', (t) async {
      final c = SettingsController.fixture();
      ProviderModelMeta? saved;
      c.onModelMetaSave = (p, m, meta) async {
        saved = meta;
        return null;
      };
      final l = await _openLevels(t, rtl: rtl, controller: c);

      final from = t.getCenter(_level('low'));
      final to = t.getCenter(_level('high'));
      final gesture = await t.startGesture(from);
      await t.pump(const Duration(milliseconds: 700));
      for (var i = 1; i <= 6; i++) {
        await gesture.moveTo(Offset.lerp(from, to, i / 6)!);
        await t.pump(const Duration(milliseconds: 40));
      }
      await gesture.up();
      await t.pumpAndSettle();

      expect(_before(t, _level('high'), _level('low'), rtl), isTrue);

      await t.tap(_saveButton(l));
      await t.pumpAndSettle();
      expect(saved?.reasoningLevels, equals(['high', 'low']));
      expect(realException(t), isNull);
    });
  }
}
