import 'package:flutter/widgets.dart' show Key, Size, Widget;
import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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

  /// What the host answers per session. Unset means "imported", which is the ordinary case.
  Future<MigrationImportResult> Function(MigrationSession session)? onImport;
  final List<({String workspacePath, MigrationSession session})> imports = [];

  @override
  Future<MigrationImportResult> importSession(
    MigrationSession session, {
    required String workspacePath,
  }) async {
    imports.add((workspacePath: workspacePath, session: session));
    final f = onImport;
    if (f == null) {
      return const MigrationImportResult(MigrationImportOutcome.imported);
    }
    return f(session);
  }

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
  // The import tests need the result card built, not scrolled to: a surface tall enough for
  // the whole section keeps the assertions about text instead of about scrolling.
  const tall = Size(390, 2400);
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

  testWidgets(
    'import selected imports every session of the ticked workspace',
    (t) async {
      final wire = _FakeWire(
        support: const MigrationSupport(
          state: MigrationSupportState.supported,
          sourceDirectory: '/home/me/.claude/projects',
        ),
        candidates: const [
          MigrationCandidate(
            workspacePath: '/home/me/api',
            label: 'api',
            sessionCount: 2,
            lastActiveMs: 1767225600000,
            sessions: [
              MigrationSession(
                  path: '/home/me/.claude/projects/-home-me-api/aaa.jsonl'),
              MigrationSession(
                  path: '/home/me/.claude/projects/-home-me-api/bbb.jsonl'),
            ],
          ),
          MigrationCandidate(
            workspacePath: '/home/me/web',
            label: 'web',
            sessionCount: 1,
            lastActiveMs: 1767139200000,
            sessions: [
              MigrationSession(
                  path: '/home/me/.claude/projects/-home-me-web/ccc.jsonl'),
            ],
          ),
        ],
      );
      await pumpAt(
        t,
        app(SettingsEnv(isDesktop: false, sessionMigration: wire)),
        phone,
      );
      await t.tap(find.byKey(scanKey));
      await t.pumpAndSettle();

      await t.tap(find.byKey(const Key('migration-pick-/home/me/api')));
      await t.pumpAndSettle();
      // The count is over sessions, not workspaces: one tick of `api` is two sessions.
      expect(find.text('2 selected'), findsOneWidget);

      await t.ensureVisible(find.byKey(const Key('migration-import')));
      await t.tap(find.byKey(const Key('migration-import')));
      await t.pumpAndSettle();

      expect(wire.imports, hasLength(2));
      expect(
        wire.imports.map((i) => i.workspacePath).toSet(),
        {'/home/me/api'},
        reason: 'only the ticked workspace, and every session in it',
      );
      expect(
        wire.imports.map((i) => i.session.sourceId).toSet(),
        {'aaa', 'bbb'},
      );
      // The result the person reads: the card has to be in the tree after the run.
      expect(
        find.text('Latest migration result', skipOffstage: false),
        findsOneWidget,
      );
      expect(
        find.text('Imported 2, skipped 0, failed 0.', skipOffstage: false),
        findsOneWidget,
      );
    },
  );

  testWidgets('nothing is importable until a candidate is ticked', (t) async {
    final wire = _FakeWire(
      support: const MigrationSupport(
        state: MigrationSupportState.supported,
        sourceDirectory: '/home/me/.claude/projects',
      ),
      candidates: const [
        MigrationCandidate(
          workspacePath: '/home/me/api',
          label: 'api',
          sessionCount: 1,
          sessions: [
            MigrationSession(
                path: '/home/me/.claude/projects/-home-me-api/aaa.jsonl'),
          ],
        ),
      ],
    );
    await pumpAt(
      t,
      app(SettingsEnv(isDesktop: false, sessionMigration: wire)),
      phone,
    );
    await t.tap(find.byKey(scanKey));
    await t.pumpAndSettle();

    await t.ensureVisible(find.byKey(const Key('migration-import')));
    await t.tap(find.byKey(const Key('migration-import')));
    await t.pumpAndSettle();
    // A press on a button with nothing selected must not import the whole list.
    expect(wire.imports, isEmpty);
    expect(find.text('0 selected'), findsOneWidget);
  });

  test('a session the host already has is a skip, and the bar still moves', () {
    final tally = MigrationImportTally(2)
      ..record(MigrationImportOutcome.imported)
      ..record(MigrationImportOutcome.alreadyImported);
    expect(tally.imported, 1);
    expect(tally.skipped, 1);
    expect(tally.failures, isEmpty);
    // Already imported is completed work: the run is done and the bar reached the end.
    expect(tally.done, 2);
    expect(tally.percent, 100);
    expect(tally.finished, isTrue);
  });

  test('a failed call is reported and does not move the bar', () {
    final tally = MigrationImportTally(3)
      ..record(MigrationImportOutcome.imported)
      ..record(MigrationImportOutcome.failed, detail: 'gone')
      ..record(MigrationImportOutcome.alreadyImported);
    expect(tally.imported, 1);
    expect(tally.skipped, 1);
    expect(tally.failures, ['gone']);
    // Two of three completed: the failure is not progress, so the bar reads 66 and not 100.
    expect(tally.done, 2);
    expect(tally.percent, 66);
    expect(tally.finished, isTrue);
  });

  test('a session id comes from the file name alone', () {
    const a = '/home/me/.claude/projects/-home-me-api/2f9c.jsonl';
    const b = '/mnt/backup/-home-me-api/2f9c.jsonl';
    expect(MigrationSession.sourceIdOf(a), '2f9c');
    expect(
      MigrationSession.sourceIdOf(b),
      MigrationSession.sourceIdOf(a),
      reason: 'the same session found at another path is the same import, '
          'which is what makes a re-import a skip',
    );
    expect(
      MigrationSession.sourceIdOf('/x/other.jsonl'),
      isNot(MigrationSession.sourceIdOf(a)),
    );
  });
}
