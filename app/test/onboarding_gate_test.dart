import 'package:flutter/widgets.dart' show Key, SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/bootstrap.dart';
import 'package:reev_app/screens/onboarding_gate.dart' show onboardingDoneKey;
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_app/shell/session_migration.dart'
    show sessionMigrationWireProvider;
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';

/// The mount, tested from the outside: a real bootstrap, a saved connection, and the kv store
/// a device would have. Asserting the dialog exists would only prove the widget; these tests
/// prove the first-run dialog is reachable from the app's own launch path, which is the thing
/// that was missing (no import of reev_onboarding anywhere in app/lib, no route, no shell string).

WorkspaceList _list(Map<String, dynamic> hub) => WorkspaceList([
  for (final w in hub['workspaces'] as List)
    WorkspaceEntry.fromJson((w as Map).cast<String, dynamic>()),
], activeWorkspaceKey: hub['activeWorkspaceKey'] as String?);

const _hub = {
  'workspaces': [
    {
      'workspacePath': '/work/a',
      'label': 'a',
      'kind': 'local',
      'connectionState': 'online',
    },
  ],
  'activeWorkspaceKey': '/work/a',
};

/// A wire whose scan finds one workspace with two sessions, and whose import records what it
/// was asked for. No host: this is the wizard's own path, driven from its own buttons.
class _FakeMigrationWire implements SessionMigrationWire {
  final List<({String workspacePath, MigrationSession session})> imports = [];

  @override
  Future<MigrationSupport> probe() async => const MigrationSupport(
    state: MigrationSupportState.supported,
    sourceDirectory: '/home/me/.claude/projects',
  );

  @override
  Future<MigrationScan> scan({
    required MigrationRange range,
    String? workspacePath,
  }) async => const MigrationScan(
    candidates: [
      MigrationCandidate(
        workspacePath: '/work/a',
        label: 'a',
        sessionCount: 2,
        sessions: [
          MigrationSession(path: '/home/me/.claude/projects/-work-a/one.jsonl'),
          MigrationSession(path: '/home/me/.claude/projects/-work-a/two.jsonl'),
        ],
      ),
    ],
  );

  @override
  Future<MigrationImportResult> importSession(
    MigrationSession session, {
    required String workspacePath,
  }) async {
    imports.add((workspacePath: workspacePath, session: session));
    return const MigrationImportResult(MigrationImportOutcome.imported);
  }
}

EnvFactory _envWithWire(SessionMigrationWire wire) =>
    (c) => ConnectedEnv(
      overrides: [
        ...fakeTransportOverrides(),
        sessionMigrationWireProvider.overrideWithValue(wire),
      ],
      listWorkspaces: () async => _list(_hub),
    );

EnvFactory _env() =>
    (c) => ConnectedEnv(
      overrides: fakeTransportOverrides(),
      listWorkspaces: () async => _list(_hub),
    );

Future<void> _settle(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);
  final conn = HubConnection(
    uri: Uri.parse('ws://h:1'),
    token: 'tok',
    clientId: 'app-1',
  );
  const dialog = Key('onboarding-dialog');

  testWidgets('a fresh install reaches the sessions step of the wizard', (
    t,
  ) async {
    final kv = MemoryKvStore();
    final repo = ConnectionRepository(kv)..save(conn);
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env()));
    await _settle(t);

    expect(find.byKey(dialog), findsOneWidget);
    expect(find.text('Start Reev'), findsOneWidget);

    // The welcome split's second action opens the wizard, and the wizard's first step is the
    // session scan. Reaching "Scan sessions" is reaching the step the row was about.
    await t.tap(find.text('Migration Guide'));
    await t.pump(const Duration(milliseconds: 100));

    expect(find.text('Scan sessions'), findsOneWidget);
    expect(find.text('Sessions'), findsWidgets);
  });

  testWidgets(
    'Start Reev records the decision, and the next launch asks nothing',
    (t) async {
      final kv = MemoryKvStore();
      final repo = ConnectionRepository(kv)..save(conn);
      await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env()));
      await _settle(t);
      expect(find.byKey(dialog), findsOneWidget);

      await t.tap(find.text('Start Reev'));
      await _settle(t);

      expect(find.byKey(dialog), findsNothing);
      expect(kv.getItem(onboardingDoneKey), '1');

      // Relaunch against the same store: the dialog is gone for good, which is the difference
      // between a first-run prompt and a nag.
      await t.pumpWidget(const SizedBox());
      await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env()));
      await _settle(t);
      expect(find.byKey(dialog), findsNothing);
    },
  );

  testWidgets(
    'a device that has already been through it goes straight to the app',
    (t) async {
      final kv = MemoryKvStore()..setItem(onboardingDoneKey, '1');
      final repo = ConnectionRepository(kv)..save(conn);
      await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env()));
      await _settle(t);

      expect(find.byKey(dialog), findsNothing);
      // The app underneath is the real one, not a placeholder: the home composer is mounted.
      expect(find.byType(ReevComposerView), findsOneWidget);
    },
  );

  testWidgets('Begin migration imports the sessions the scan listed', (
    t,
  ) async {
    final wire = _FakeMigrationWire();
    final kv = MemoryKvStore();
    final repo = ConnectionRepository(kv)..save(conn);
    await t.pumpWidget(
      ReevBootstrap(repo: repo, envFactory: _envWithWire(wire)),
    );
    await _settle(t);

    await t.tap(find.text('Migration Guide'));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('Scan sessions'));
    await _settle(t);

    // The wizard selects the workspaces its scan found, so nothing has to be ticked; the
    // steps between the scan and the import are walked the way a person walks them.
    var presses = 0;
    while (find.text('Begin migration').evaluate().isEmpty && presses < 8) {
      await t.tap(find.text('Continue'));
      await _settle(t);
      presses++;
    }
    expect(find.text('Begin migration'), findsOneWidget);

    await t.tap(find.text('Begin migration'));
    await _settle(t);

    expect(wire.imports, hasLength(2));
    expect(wire.imports.map((i) => i.workspacePath).toSet(), {'/work/a'});
    expect(wire.imports.map((i) => i.session.sourceId).toSet(), {'one', 'two'});
  });
}
