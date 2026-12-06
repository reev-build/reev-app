import 'package:flutter/widgets.dart'
    show Directionality, Key, Size, TextDirection, Widget;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show TextField;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A wire whose reads and writes are scripted, so each rule can be driven from the outside: what the
/// file holds, and what the route does with a write.
class _ScriptedWire {
  _ScriptedWire({required this.file, this.onWrite});

  DbPoolIdleValue file;
  Future<DbPoolIdleValue> Function(int minutes)? onWrite;
  int reads = 0;
  final List<int> writes = [];

  Future<DbPoolIdleValue> call(int? minutes) async {
    if (minutes == null) {
      reads++;
      return file;
    }
    writes.add(minutes);
    final handler = onWrite;
    if (handler != null) return handler(minutes);
    file = DbPoolIdleValue(
      minutes: minutes,
      isDefault: false,
      neverCloses: minutes == 0,
    );
    return file;
  }
}

void main() {
  const phone = Size(390, 844);
  const fieldKey = Key('db-pool-idle-field');
  const saveKey = Key('db-pool-idle-save');

  Widget app(_ScriptedWire wire) => settingsApp(
    section: SettingsSectionId.general,
    env: SettingsEnv(isDesktop: true, isMac: true, dbPoolIdleWire: wire.call),
  );

  testWidgets('a value the file does not hold is labelled as the default', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(minutes: 90, isDefault: true),
    );
    await pumpAt(t, app(wire), phone);

    expect(find.byKey(fieldKey), findsOneWidget);
    expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '90');
    expect(find.text('Default: 90 minutes'), findsOneWidget);
    // Read once on mount; nothing was written to look.
    expect(wire.reads, 1);
    expect(wire.writes, isEmpty);
  });

  testWidgets('0 is worded as never closing, not as a number of minutes', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(
        minutes: 0,
        isDefault: false,
        neverCloses: true,
      ),
    );
    await pumpAt(t, app(wire), phone);

    expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '0');
    expect(find.text('Never closes by age'), findsOneWidget);
    expect(find.text('Saved'), findsNothing);
  });

  testWidgets('a stored value the rule cannot use says so instead of passing '
      'its fallback off as the choice', (t) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(
        minutes: 90,
        isDefault: true,
        fault: 'settings.dbPoolIdle.unusable',
      ),
    );
    await pumpAt(t, app(wire), phone);

    expect(
      find.text(
        'The stored value is not a usable number of minutes, so the default applies.',
      ),
      findsOneWidget,
    );
    expect(find.text('Default: 90 minutes'), findsNothing);
  });

  testWidgets(
    'after a save the field shows what the file holds, not what was typed',
    (t) async {
      final wire = _ScriptedWire(
        file: const DbPoolIdleValue(minutes: 90, isDefault: false),
        // The route stored something other than what we sent: the file is the truth.
        onWrite: (_) async =>
            const DbPoolIdleValue(minutes: 30, isDefault: false),
      );
      await pumpAt(t, app(wire), phone);

      await t.ensureVisible(find.byKey(fieldKey));
      await t.enterText(find.byKey(fieldKey), '45');
      await t.ensureVisible(find.byKey(saveKey));
      await t.tap(find.byKey(saveKey));
      await t.pumpAndSettle();

      expect(wire.writes, [45]);
      expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '30');
      expect(find.text('Saved'), findsOneWidget);
    },
  );

  testWidgets('a refused number shows the route\'s message and is not clamped', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(minutes: 90, isDefault: false),
      onWrite: (_) async => throw const DbPoolIdleRejected(
        message: '2000 is outside 0..=1440',
        min: 0,
        max: 1440,
        value: 2000,
      ),
    );
    await pumpAt(t, app(wire), phone);

    await t.ensureVisible(find.byKey(fieldKey));
    await t.enterText(find.byKey(fieldKey), '2000');
    await t.ensureVisible(find.byKey(saveKey));
    await t.tap(find.byKey(saveKey));
    await t.pumpAndSettle();

    expect(wire.writes, [2000]);
    expect(find.text('2000 is outside 0..=1440'), findsOneWidget);
    // Not snapped to 1440: a number the person did not type is not their choice.
    expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '2000');
  });

  testWidgets(
    'a missing route says it cannot save, and does not revert the number',
    (t) async {
      final wire = _ScriptedWire(
        file: const DbPoolIdleValue(minutes: 90, isDefault: false),
        onWrite: (_) async => throw const DbPoolIdleUnavailable(),
      );
      await pumpAt(t, app(wire), phone);

      await t.ensureVisible(find.byKey(fieldKey));
      await t.enterText(find.byKey(fieldKey), '120');
      await t.ensureVisible(find.byKey(saveKey));
      await t.tap(find.byKey(saveKey));
      await t.pumpAndSettle();

      expect(
        find.text('Cannot save right now. The idle timeout is unchanged.'),
        findsOneWidget,
      );
      expect(t.widget<TextField>(find.byKey(fieldKey)).controller!.text, '120');
    },
  );

  testWidgets('a non-number never reaches the route', (t) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(minutes: 90, isDefault: false),
    );
    await pumpAt(t, app(wire), phone);

    await t.ensureVisible(find.byKey(fieldKey));
    await t.enterText(find.byKey(fieldKey), '1 hour');
    await t.ensureVisible(find.byKey(saveKey));
    await t.tap(find.byKey(saveKey));
    await t.pumpAndSettle();

    expect(wire.writes, isEmpty);
    expect(
      find.text('Enter a whole number of minutes from 0 to 1440.'),
      findsOneWidget,
    );
  });

  testWidgets('no route means no row at all', (t) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(minutes: 90, isDefault: true),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: const SettingsEnv(isDesktop: true, isMac: true),
      ),
      phone,
    );

    expect(find.byKey(fieldKey), findsNothing);
    expect(wire.reads, 0);
  });

  testWidgets('Arabic 390: the row speaks Arabic and the English words are gone', (
    t,
  ) async {
    final wire = _ScriptedWire(
      file: const DbPoolIdleValue(minutes: 90, isDefault: true),
    );
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.general,
        env: SettingsEnv(
          isDesktop: true,
          isMac: true,
          dbPoolIdleWire: wire.call,
        ),
        rtl: true,
      ),
      phone,
    );

    final row = find.byKey(fieldKey);
    expect(row, findsOneWidget);
    expect(
      Directionality.of(t.element(row)),
      TextDirection.rtl,
      reason:
          'an Arabic row laid out left-to-right is a picture of the English one',
    );
    // Title, unit and the default note all come from the catalog now; the two
    // English strings below are what a section still holding its own defaults
    // renders instead.
    expect(find.text('مهلة خمول الاتصال الدافئ'), findsOneWidget);
    expect(find.text('دقيقة'), findsOneWidget);
    expect(find.text('الافتراضي: 90 دقيقة'), findsOneWidget);
    expect(find.text('Warm connection idle timeout'), findsNothing);
    expect(find.text('Default: 90 minutes'), findsNothing);

    // The refusal carries two placeholders. In Arabic they have to land in the
    // Arabic sentence, with the worker's own range and nothing written.
    await t.enterText(find.byKey(fieldKey), 'abc');
    await t.ensureVisible(find.byKey(saveKey));
    await t.pumpAndSettle();
    await t.tap(find.byKey(saveKey));
    await t.pumpAndSettle();
    expect(
      find.text('أدخل عددًا صحيحًا من الدقائق بين 0 و1440.'),
      findsOneWidget,
    );
    expect(wire.writes, isEmpty);
    expect(realException(t), isNull);
  });
}
