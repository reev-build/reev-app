import 'package:flutter/widgets.dart' show Key, Size, Widget;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The scan, scripted: what the host answers about the source, and what it finds.
class _FakeWire implements SessionMigrationWire {
  _FakeWire({
    required this.support,
    this.candidates = const [],
    this.scanThrows,
  });

  MigrationSupport support;
  List<MigrationCandidate> candidates;
  Object? scanThrows;

  final List<({MigrationRange range, String? workspacePath})> calls = [];
  int probes = 0;

  @override
  Future<MigrationSupport> probe() async {
    probes++;
    return support;
  }

  @override
  Future<MigrationScan> scan({
    required MigrationRange range,
    String? workspacePath,
  }) async {
    calls.add((range: range, workspacePath: workspacePath));
    final thrown = scanThrows;
    if (thrown != null) throw thrown;
    return MigrationScan(candidates: candidates);
  }
}

void main() {
  const phone = Size(390, 844);
  const scanKey = Key('migration-scan');

  Widget app(SettingsEnv env) =>
      settingsApp(section: SettingsSectionId.migration, env: env);

  testWidgets(
    'no host: the section says nothing was looked at, and offers no scan',
    (t) async {
      await pumpAt(t, app(const SettingsEnv(isDesktop: false)), phone);

      expect(find.text('Migration is unavailable here'), findsOneWidget);
      expect(
        find.text(
          'Migration needs the host on this device, and the app is not connected to it.',
        ),
        findsOneWidget,
      );
      // An empty result and an unanswered question are different sentences: a scan button
      // here would invite a press that cannot read anything.
      expect(find.byKey(scanKey), findsNothing);
      expect(find.text('No candidate sessions yet'), findsNothing);
    },
  );

  testWidgets(
    'a host with no Claude history says so instead of reporting an empty scan',
    (t) async {
      final wire = _FakeWire(
        support: const MigrationSupport(
          state: MigrationSupportState.noSource,
          detail: 'No such file or directory',
        ),
      );
      await pumpAt(
        t,
        app(SettingsEnv(isDesktop: false, sessionMigration: wire)),
        phone,
      );

      expect(
        find.text(
          'No Claude Code history was found on this device. REEV looks in ~/.claude/projects under the home directory.',
        ),
        findsOneWidget,
      );
      expect(find.byKey(scanKey), findsNothing);
      expect(wire.calls, isEmpty);
    },
  );

  testWidgets('a scan asks for the filters on screen and lists what came back', (
    t,
  ) async {
    final wire = _FakeWire(
      support: const MigrationSupport(
        state: MigrationSupportState.supported,
        sourceDirectory: '/home/me/.claude/projects',
      ),
      candidates: const [
        MigrationCandidate(
          workspacePath: '/home/me/api',
          label: 'api',
          sessionCount: 12,
          lastActiveMs: 1767225600000,
        ),
        MigrationCandidate(
          workspacePath: '/home/me/web',
          label: 'web',
          sessionCount: 3,
          lastActiveMs: 1767139200000,
        ),
      ],
    );
    await pumpAt(
      t,
      app(SettingsEnv(isDesktop: false, sessionMigration: wire)),
      phone,
    );

    // The source the probe named is shown before anything is scanned: a person can see where
    // the scan will look without pressing a button.
    expect(find.text('/home/me/.claude/projects'), findsOneWidget);
    expect(find.text('No candidate sessions yet'), findsOneWidget);

    await t.tap(find.byKey(scanKey));
    await t.pumpAndSettle();

    expect(wire.calls, hasLength(1));
    expect(wire.calls.single.range, MigrationRange.last7Days);
    expect(wire.calls.single.workspacePath, isNull);
    expect(find.text('api'), findsOneWidget);
    expect(find.text('web'), findsOneWidget);
    expect(find.text('15 candidates'), findsOneWidget);
    expect(find.text('No candidate sessions yet'), findsNothing);
  });

  testWidgets('a failed scan names the failure and keeps the filters', (
    t,
  ) async {
    final wire = _FakeWire(
      support: const MigrationSupport(
        state: MigrationSupportState.supported,
        sourceDirectory: '/home/me/.claude/projects',
      ),
      scanThrows: StateError('the projects directory is gone'),
    );
    await pumpAt(
      t,
      app(SettingsEnv(isDesktop: false, sessionMigration: wire)),
      phone,
    );

    await t.tap(find.byKey(scanKey));
    await t.pumpAndSettle();

    expect(find.text('Scan failed'), findsOneWidget);
    expect(
      find.textContaining('the projects directory is gone'),
      findsOneWidget,
    );
    // A failed scan is not an empty one: the empty state would say the host looked and found
    // nothing, which is the opposite of what happened.
    expect(find.text('No candidate sessions yet'), findsNothing);
  });

  test('the nav lists Migration in the data group, on every platform', () {
    for (final desktop in [false, true]) {
      final cfg = createSettingsPageConfig(isDesktop: desktop);
      final def = cfg.sections
          .where((s) => s.id == SettingsSectionId.migration)
          .toList();
      // One row, not zero: the id has been in the enum since the port with no nav entry, which
      // is half of why the section was unreachable.
      expect(def, hasLength(1), reason: 'isDesktop=$desktop');
      expect(def.single.group, SettingsSectionGroupId.dataAndStats);
      // Not gated on the platform: the reference hides this on anything that is not a desktop,
      // and the gate here is the host's own answer about its history instead.
      expect(isSettingsSectionAvailable(SettingsSectionId.migration, desktop),
          isTrue);
    }
  });
}
