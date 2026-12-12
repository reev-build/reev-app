import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart' show ReevSwitch;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The subagent enable switch takes its answer.
///
/// Mutation check (this is what the assertion is for): make
/// `_SubagentEnableRowState._toggle` ignore the answer it gets back - drop the
/// rollback in the `else` branch so the switch keeps the value it moved to -
/// and the first test fails on the switch value. Reference:
/// `SubagentsSection.tsx` `handleToggle`, which re-reads the list after a failed
/// `setEnabled` so the control lands back on the stored value; the message
/// itself is the caller's (a toast on a localized sentence), because the hub's
/// reason is English prose and this screen is drawn in Arabic too.
void main() {
  const phone = Size(390, 844);

  SubagentItem agent({bool enabled = true}) => SubagentItem(
        name: 'reviewer',
        description: 'Reviews diffs',
        id: 'agent-1',
        enabled: enabled,
      );

  testWidgets('a refused toggle puts the switch back and commits nothing',
      (t) async {
    final calls = <String>[];
    final c = SettingsController.fixture()
      ..subagents = [agent()]
      ..onSubagentToggle = (item, v) async {
        calls.add('${item.name}:$v');
        return 'fault.service.unavailable';
      };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      phone,
    );
    expect(find.byType(ReevSwitch), findsOneWidget);
    expect(t.widget<ReevSwitch>(find.byType(ReevSwitch)).value, isTrue);

    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();

    expect(calls, ['reviewer:false'], reason: 'the change still goes out');
    expect(
      t.widget<ReevSwitch>(find.byType(ReevSwitch)).value,
      isTrue,
      reason: 'the switch must not show a value the hub refused',
    );
    expect(c.subagents.single.enabled, isTrue,
        reason: 'and the controller must not keep it either');
    expect(realException(t), isNull);
  });

  testWidgets('an accepted toggle keeps the new value', (t) async {
    final c = SettingsController.fixture()
      ..subagents = [agent()]
      ..onSubagentToggle = (item, v) async => null;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      phone,
    );
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();

    expect(t.widget<ReevSwitch>(find.byType(ReevSwitch)).value, isFalse);
    expect(c.subagents.single.enabled, isFalse);
    expect(realException(t), isNull);
  });

  testWidgets('a hook that throws is a refusal too', (t) async {
    final c = SettingsController.fixture()
      ..subagents = [agent()]
      ..onSubagentToggle = (item, v) async => throw StateError('boom');
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      phone,
    );
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();

    expect(t.widget<ReevSwitch>(find.byType(ReevSwitch)).value, isTrue);
    expect(c.subagents.single.enabled, isTrue);
    expect(realException(t), isNull);
  });

  testWidgets('with no hub channel the switch still records the change',
      (t) async {
    final c = SettingsController.fixture()..subagents = [agent()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      phone,
    );
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();

    expect(t.widget<ReevSwitch>(find.byType(ReevSwitch)).value, isFalse);
    expect(c.subagents.single.enabled, isFalse);
    expect(realException(t), isNull);
  });
}
