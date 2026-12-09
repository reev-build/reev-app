import 'package:flutter/widgets.dart' show Key, Size;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A wire whose reads and writes are scripted, so each rule can be driven from the outside: what the
/// settings file holds, and what the route does with a write.
class _ScriptedWire {
  _ScriptedWire({required this.file, this.onWrite});

  AskAutoResolutionValue file;
  Future<AskAutoResolutionValue> Function(bool enabled)? onWrite;
  int reads = 0;
  final List<bool> writes = [];

  Future<AskAutoResolutionValue> call(bool? enabled) async {
    if (enabled == null) {
      reads++;
      return file;
    }
    writes.add(enabled);
    final handler = onWrite;
    if (handler != null) return handler(enabled);
    file = AskAutoResolutionValue(enabled: enabled, isDefault: false);
    return file;
  }
}

void main() {
  const phone = Size(390, 844);

  Finder switchIn() => find.descendant(
    of: find.byType(AskAutoResolutionRow),
    matching: find.byType(SettingsSwitch),
  );

  testWidgets('the switch shows what the file holds, read once on mount', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const AskAutoResolutionValue(enabled: false, isDefault: false),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          askAutoResolutionWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(switchIn());
    // Off in the file, off on screen: the row does not carry its own default.
    expect(t.widget<SettingsSwitch>(switchIn()).value, isFalse);
    expect(wire.reads, 1);
    expect(wire.writes, isEmpty);
  });

  testWidgets('a file that has no key shows the engine default it is using', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const AskAutoResolutionValue(enabled: true, isDefault: true),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          askAutoResolutionWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(switchIn());
    expect(t.widget<SettingsSwitch>(switchIn()).value, isTrue);
    expect(wire.writes, isEmpty);
  });

  testWidgets('the switch follows the route\'s answer, not the tap', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const AskAutoResolutionValue(enabled: true, isDefault: false),
      // The route stored the old value: the file is the truth, so the row follows the answer.
      onWrite: (_) async =>
          const AskAutoResolutionValue(enabled: true, isDefault: false),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          askAutoResolutionWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(switchIn());
    await t.tap(switchIn());
    await t.pumpAndSettle();

    expect(wire.writes, [false]);
    expect(t.widget<SettingsSwitch>(switchIn()).value, isTrue);
  });

  testWidgets('a write that did not land leaves the switch where it was', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const AskAutoResolutionValue(enabled: true, isDefault: false),
      onWrite: (_) async => throw const AskAutoResolutionUnavailable(),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          askAutoResolutionWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(switchIn());
    await t.tap(switchIn());
    await t.pumpAndSettle();

    expect(wire.writes, [false]);
    // Not moved: the engine still has it on, so the switch must not say off.
    expect(t.widget<SettingsSwitch>(switchIn()).value, isTrue);
    expect(find.byKey(const Key('ask-auto-resolution-note')), findsOneWidget);
    expect(find.text('Save failed'), findsOneWidget);
  });

  testWidgets('a refusal shows the route\'s reason and does not move', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const AskAutoResolutionValue(enabled: false, isDefault: false),
      onWrite: (_) async =>
          throw const AskAutoResolutionRejected('enabled must be a boolean'),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          askAutoResolutionWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(switchIn());
    await t.tap(switchIn());
    await t.pumpAndSettle();

    expect(t.widget<SettingsSwitch>(switchIn()).value, isFalse);
    expect(find.text('enabled must be a boolean'), findsOneWidget);
  });

  testWidgets('no route, no row: a control with nowhere to write is not one', (
    t,
  ) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: const SettingsEnv(isDesktop: true, isMac: true),
      ),
      phone,
    );

    expect(find.byType(AskAutoResolutionRow), findsNothing);
  });
}
