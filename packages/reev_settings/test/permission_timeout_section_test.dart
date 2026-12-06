import 'package:flutter/widgets.dart' show Key, Size;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show TextField;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A wire whose reads and writes are scripted, so each rule can be driven from
/// the outside: what the file holds, and what the route does with a write.
class _ScriptedWire {
  _ScriptedWire({required this.file, this.onWrite});

  PermissionTimeoutValue file;
  Future<PermissionTimeoutValue> Function(int seconds)? onWrite;
  int reads = 0;
  final List<int> writes = [];

  Future<PermissionTimeoutValue> call(int? seconds) async {
    if (seconds == null) {
      reads++;
      return file;
    }
    writes.add(seconds);
    final handler = onWrite;
    if (handler != null) return handler(seconds);
    file = PermissionTimeoutValue(seconds: seconds, isDefault: false);
    return file;
  }
}

void main() {
  const phone = Size(390, 844);
  const fieldKey = Key('permission-timeout-field');
  const saveKey = Key('permission-timeout-save');

  testWidgets('a value the file does not hold is labelled as the default', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const PermissionTimeoutValue(seconds: 120, isDefault: true),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          permissionTimeoutWire: wire.call,
        ),
      ),
      phone,
    );

    expect(find.byKey(fieldKey), findsOneWidget);
    expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '120');
    expect(find.text('Default: 120 seconds'), findsOneWidget);
    // The read happened once, on mount, and nothing was written to look.
    expect(wire.reads, 1);
    expect(wire.writes, isEmpty);
  });

  testWidgets(
    'after a save the field shows what the file holds, not what was typed',
    (t) async {
      final wire = _ScriptedWire(
        file: const PermissionTimeoutValue(seconds: 120, isDefault: false),
        // The route stored something other than what we sent: the file is the
        // truth, so the row must follow the answer.
        onWrite: (_) async =>
            const PermissionTimeoutValue(seconds: 240, isDefault: false),
      );
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.general,
          env: SettingsEnv(
            isDesktop: true,
            isMac: true,
            permissionTimeoutWire: wire.call,
          ),
        ),
        phone,
      );

      await t.ensureVisible(find.byKey(fieldKey));
      await t.enterText(find.byKey(fieldKey), '300');
      await t.ensureVisible(find.byKey(saveKey));
      await t.tap(find.byKey(saveKey));
      await t.pumpAndSettle();

      expect(wire.writes, [300]);
      expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '240');
      expect(find.text('Saved'), findsOneWidget);
    },
  );

  testWidgets('a refused number shows the route\'s message and is not clamped', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const PermissionTimeoutValue(seconds: 120, isDefault: false),
      onWrite: (_) async => throw const PermissionTimeoutRejected(
        message: 'Value must be between 30 and 3600 seconds.',
        min: 30,
        max: 3600,
        value: 5,
      ),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          permissionTimeoutWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(find.byKey(fieldKey));
    await t.enterText(find.byKey(fieldKey), '5');
    await t.ensureVisible(find.byKey(saveKey));
    await t.tap(find.byKey(saveKey));
    await t.pumpAndSettle();

    expect(wire.writes, [5]);
    expect(
      find.text('Value must be between 30 and 3600 seconds.'),
      findsOneWidget,
    );
    // Not snapped to 30: a number the person did not type is not their choice.
    expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '5');
  });

  testWidgets(
    'a missing route says it cannot save, and does not revert the number',
    (t) async {
      final wire = _ScriptedWire(
        file: const PermissionTimeoutValue(seconds: 120, isDefault: false),
        onWrite: (_) async => throw const PermissionTimeoutUnavailable(),
      );
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.general,
          env: SettingsEnv(
            isDesktop: true,
            isMac: true,
            permissionTimeoutWire: wire.call,
          ),
        ),
        phone,
      );

      await t.ensureVisible(find.byKey(fieldKey));
      await t.enterText(find.byKey(fieldKey), '300');
      await t.ensureVisible(find.byKey(saveKey));
      await t.tap(find.byKey(saveKey));
      await t.pumpAndSettle();

      expect(
        find.text('Cannot save right now. The current timeout is unchanged.'),
        findsOneWidget,
      );
      expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '300');
    },
  );

  testWidgets('a non-number never reaches the route', (t) async {
    final wire = _ScriptedWire(
      file: const PermissionTimeoutValue(seconds: 120, isDefault: false),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          permissionTimeoutWire: wire.call,
        ),
      ),
      phone,
    );

    await t.ensureVisible(find.byKey(fieldKey));
    await t.enterText(find.byKey(fieldKey), '2 min');
    await t.ensureVisible(find.byKey(saveKey));
    await t.tap(find.byKey(saveKey));
    await t.pumpAndSettle();

    expect(wire.writes, isEmpty);
    expect(
      find.text('Enter a whole number from 30 to 3600 seconds.'),
      findsOneWidget,
    );
  });

  testWidgets('with no wire the row renders nothing at all', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: const SettingsEnv(isDesktop: true, isMac: true),
      ),
      phone,
    );

    expect(find.byKey(fieldKey), findsNothing);
    expect(find.text('Permission timeout'), findsNothing);
  });
}
