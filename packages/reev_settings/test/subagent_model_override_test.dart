import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _levels = [
  (value: 'low', label: 'Low'),
  (value: 'high', label: 'High'),
];

SettingsController _ctl({SubagentModelSel? explore}) {
  final c = SettingsController.fixture();
  c.subagents = [
    const SubagentItem(
      name: 'general-purpose',
      builtIn: true,
      id: 'built-in:built-in:general-purpose',
    ),
    SubagentItem(
      name: 'Explore',
      builtIn: true,
      id: 'built-in:built-in:explore',
      modelOverride: explore,
    ),
    const SubagentItem(
      name: 'demo:reviewer',
      fromPlugin: true,
      id: 'plugin:demo@mkt:reviewer',
    ),
  ];
  c.subagentModels = const [
    SubagentModelChoice(
      providerId: 'zcode',
      providerName: 'ZCode',
      modelId: 'opus',
      label: 'Opus',
      levels: _levels,
      defaultLevel: 'low',
      // The hub sends the wire level; config maps it to the name the app
      // shows everywhere else ("low" -> "minimal").
      levelMap: {'low': 'minimal'},
    ),
    SubagentModelChoice(
      providerId: 'zcode',
      providerName: 'ZCode',
      modelId: 'haiku',
      label: 'Haiku',
    ),
  ];
  return c;
}

Future<void> _pump(WidgetTester t, SettingsController c) => pumpAt(
  t,
  settingsApp(section: SettingsSectionId.subagents, controller: c),
  const Size(390, 1600),
);

void main() {
  testWidgets('built-in and plugin rows both get the override control', (t) async {
    final c = _ctl();
    c.onSubagentModelOverride = (a, s) async => null;
    await _pump(t, c);
    expect(find.byKey(const ValueKey('subagent.model.general-purpose')), findsOneWidget);
    expect(find.byKey(const ValueKey('subagent.model.Explore')), findsOneWidget);
    expect(find.byKey(const ValueKey('subagent.model.demo:reviewer')), findsOneWidget);
    // No override: the default entry is shown and no reasoning control.
    expect(find.text('Inherit default'), findsNWidgets(3));
    expect(find.byKey(const ValueKey('subagent.reasoning.Explore')), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('picking a model saves at once with its default level', (t) async {
    final c = _ctl();
    SubagentItem? gotAgent;
    SubagentModelSel? got;
    var calls = 0;
    c.onSubagentModelOverride = (a, s) async {
      calls++;
      gotAgent = a;
      got = s;
      return null;
    };
    await _pump(t, c);
    await t.tap(find.byKey(const ValueKey('subagent.model.Explore')));
    await t.pumpAndSettle();
    await t.tap(find.text('ZCode / Opus').last);
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(gotAgent?.id, 'built-in:built-in:explore');
    expect(got, const SubagentModelSel('zcode', 'opus', 'low'));
    // Reasoning control appears for a model with levels.
    expect(find.byKey(const ValueKey('subagent.reasoning.Explore')), findsOneWidget);
  });

  testWidgets('plugin agent save is addressed by its plugin: id', (t) async {
    final c = _ctl();
    SubagentItem? gotAgent;
    c.onSubagentModelOverride = (a, s) async {
      gotAgent = a;
      return null;
    };
    await _pump(t, c);
    await t.tap(find.byKey(const ValueKey('subagent.model.demo:reviewer')));
    await t.pumpAndSettle();
    await t.tap(find.text('ZCode / Haiku').last);
    await t.pumpAndSettle();
    expect(gotAgent?.id, 'plugin:demo@mkt:reviewer');
  });

  testWidgets('changing the reasoning level saves the same model', (t) async {
    final c = _ctl(explore: const SubagentModelSel('zcode', 'opus', 'low'));
    SubagentModelSel? got;
    c.onSubagentModelOverride = (a, s) async {
      got = s;
      return null;
    };
    await _pump(t, c);
    await t.tap(find.byKey(const ValueKey('subagent.reasoning.Explore')));
    await t.pumpAndSettle();
    await t.tap(find.text('High').last);
    await t.pumpAndSettle();
    expect(got, const SubagentModelSel('zcode', 'opus', 'high'));
  });

  testWidgets('the wire level shows under its mapped name', (t) async {
    final c = _ctl(explore: const SubagentModelSel('zcode', 'opus', 'low'));
    c.onSubagentModelOverride = (a, s) async => null;
    await _pump(t, c);
    // The stored value stays the wire level; only the label is mapped.
    await t.tap(find.byKey(const ValueKey('subagent.reasoning.Explore')));
    await t.pumpAndSettle();
    expect(find.text('Minimal'), findsWidgets);
  });

  testWidgets('Inherit default clears the override (null selection)', (t) async {
    final c = _ctl(explore: const SubagentModelSel('zcode', 'opus', 'high'));
    var calls = 0;
    SubagentModelSel? got = const SubagentModelSel('x', 'y');
    c.onSubagentModelOverride = (a, s) async {
      calls++;
      got = s;
      return null;
    };
    await _pump(t, c);
    expect(find.text('ZCode / Opus'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('subagent.model.Explore')));
    await t.pumpAndSettle();
    await t.tap(find.text('Inherit default').last);
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(got, isNull);
    expect(find.byKey(const ValueKey('subagent.reasoning.Explore')), findsNothing);
  });

  testWidgets('a failed save rolls back and shows the error', (t) async {
    final c = _ctl();
    c.onSubagentModelOverride = (a, s) async => 'hub said no';
    await _pump(t, c);
    await t.tap(find.byKey(const ValueKey('subagent.model.Explore')));
    await t.pumpAndSettle();
    await t.tap(find.text('ZCode / Opus').last);
    await t.pumpAndSettle();
    expect(find.text('hub said no'), findsOneWidget);
    // Rolled back to the default: no reasoning control, default label back.
    expect(find.byKey(const ValueKey('subagent.reasoning.Explore')), findsNothing);
    expect(find.text('Inherit default'), findsNWidgets(3));
  });

  testWidgets('no hook means no override control', (t) async {
    await _pump(t, _ctl());
    expect(find.byKey(const ValueKey('subagent.model.Explore')), findsNothing);
  });

  testWidgets('Arabic 2x: no overflow with override controls', (t) async {
    final c = _ctl(explore: const SubagentModelSel('zcode', 'opus', 'high'));
    c.onSubagentModelOverride = (a, s) async => null;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c, rtl: true, textScale: 2.0),
      const Size(390, 1600),
    );
    expect(realException(t), isNull);
  });
}
