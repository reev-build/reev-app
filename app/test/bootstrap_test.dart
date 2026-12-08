import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show PermissionRisk;
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/bootstrap.dart';
import 'package:reev_app/screens/onboarding_gate.dart' show onboardingDoneKey;
import 'package:reev_app/shell/background_notifier.dart' show runtimeRestartProvider;
import 'package:reev_app/screens/connect_screen.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_app/shell/services.dart' show activeWorkspaceIdProvider;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

import 'package:reev_app/shell/runtime_status.dart';
import 'package:reev_app/shell/runtime_start_failed.dart';

import 'support.dart';

/// Hub shape: reev/workspace/list {} -> {workspaces:[{workspacePath,
/// workspaceIdentity?, label, kind, connectionState}], activeWorkspaceKey?}.
WorkspaceList _list(Map<String, dynamic> hub) => WorkspaceList(
      [for (final w in hub['workspaces'] as List) WorkspaceEntry.fromJson((w as Map).cast<String, dynamic>())],
      activeWorkspaceKey: hub['activeWorkspaceKey'] as String?,
    );

EnvFactory _env(Map<String, dynamic> hub, {bool fail = false}) => (c) => ConnectedEnv(
      overrides: fakeTransportOverrides(),
      listWorkspaces: () async {
        if (fail) throw StateError('down');
        return _list(hub);
      },
    );


/// A store whose device has already been through the first-run dialog. The dialog is a modal
/// over the app (app/lib/screens/onboarding_gate.dart), so a test that drives the app underneath
/// it models a device that has answered it; the fresh-install path, where the dialog is the point,
/// is covered by onboarding_gate_test.dart.
MemoryKvStore _onboarded() => MemoryKvStore()..setItem(onboardingDoneKey, '1');

Future<void> _settle(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);
  final conn = HubConnection(uri: Uri.parse('ws://h:1'), token: 'tok', clientId: 'app-1');

  testWidgets('no saved connection shows the connect screen', (t) async {
    final repo = ConnectionRepository(_onboarded());
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []})));
    await _settle(t);
    expect(find.byType(ConnectScreen), findsOneWidget);
  });

  testWidgets('saved connection loads workspaces and mounts the home composer', (t) async {
    final kv = _onboarded();
    final repo = ConnectionRepository(kv)..save(conn);
    await t.pumpWidget(ReevBootstrap(
      repo: repo,
      envFactory: _env({
        'workspaces': [
          {'workspacePath': '/work/a', 'label': 'a', 'kind': 'local', 'connectionState': 'online'},
          {'workspacePath': '/work/b', 'workspaceIdentity': 'remote:ssh:dev:/work/b', 'label': 'b', 'kind': 'local'},
        ],
        'activeWorkspaceKey': 'remote:ssh:dev:/work/b',
      }),
    ));
    await _settle(t);
    expect(find.byType(ReevComposerView), findsOneWidget);
    final c = ProviderScope.containerOf(t.element(find.byType(ReevComposerView)));
    final base = c.read(activeComposerBaseProvider)!;
    expect(base.workspace.path, '/work/b');
    expect(base.workspace.identity, 'remote:ssh:dev:/work/b');
    expect(base.scope.clientNamespace, 'mobile');
    expect(c.read(activeWorkspaceIdProvider), 'remote:ssh:dev:/work/b');
  });

  testWidgets('idle-stop restart swaps in a fresh endpoint and rebuilds the scope',
      (t) async {
    final repo = ConnectionRepository(_onboarded());
    final seen = <String>[];
    final inner = _env({
      'workspaces': [
        {'workspacePath': '/work/a', 'label': 'a', 'kind': 'local', 'connectionState': 'online'},
      ],
    });
    final fresh = HubConnection(
        uri: Uri.parse('ws://h:2'), token: 'tok2', clientId: 'app-1');
    var starts = 0;
    await t.pumpWidget(ReevBootstrap(
      repo: repo,
      initialConnection: conn,
      embeddedStarter: () async {
        starts++;
        return fresh;
      },
      envFactory: (c) {
        seen.add('${c.uri}|${c.token}');
        return inner(c);
      },
    ));
    await _settle(t);
    final before = ProviderScope.containerOf(t.element(find.byType(ReevComposerView)));
    final restart = before.read(runtimeRestartProvider);
    expect(restart, isNotNull);
    await restart!();
    await _settle(t);
    expect(starts, 1);
    expect(seen, ['ws://h:1|tok', 'ws://h:2|tok2']);
    final after = ProviderScope.containerOf(t.element(find.byType(ReevComposerView)));
    expect(identical(before, after), isFalse);
    expect(repo.load(), isNull); // the embedded endpoint is never persisted
  });

  testWidgets('a hub that starts but never answers is restarted once, not forever',
      (t) async {
    final repo = ConnectionRepository(_onboarded());
    final inner = _env({
      'workspaces': [
        {'workspacePath': '/work/a', 'label': 'a', 'kind': 'local', 'connectionState': 'online'},
      ],
    });
    final fresh = HubConnection(
        uri: Uri.parse('ws://h:2'), token: 'tok2', clientId: 'app-1');
    var starts = 0;
    await t.pumpWidget(ReevBootstrap(
      repo: repo,
      initialConnection: conn,
      embeddedStarter: () async {
        starts++;
        return fresh;
      },
      envFactory: inner,
    ));
    await _settle(t);
    final restart = ProviderScope.containerOf(t.element(find.byType(ReevComposerView)))
        .read(runtimeRestartProvider);
    await restart!();
    await _settle(t);
    expect(starts, 1);
    // The restart built a new connection, whose supervisor will ask for its own
    // restart when the handshake fails. That second ask must not start the
    // service again, and it must not tear the screen down either: the
    // connection keeps retrying and the status screen keeps its own Retry and
    // Change server, which are the user's to press.
    final again = ProviderScope.containerOf(t.element(find.byType(ReevComposerView)))
        .read(runtimeRestartProvider);
    expect(again, isNotNull, reason: 'the new connection gets its own supervisor');
    await again!();
    await _settle(t);
    expect(starts, 1, reason: 'one automatic restart per launch');
    expect(find.byType(ReevComposerView), findsOneWidget,
        reason: 'the refused path leaves the screen on its own load, not on a panel');
    expect(find.byType(RuntimeStartFailedPanel), findsNothing,
        reason: 'no reason is invented for a refusal the user did not see fail');
    expect(embeddedStartError.value, isNull,
        reason: 'the refusal must not write a reason into the app-wide notifier');
  });

  testWidgets('empty workspace list shows status with retry, no composer', (t) async {
    final repo = ConnectionRepository(_onboarded())..save(conn);
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []})));
    await _settle(t);
    expect(find.byType(ReevComposerView), findsNothing);
    expect(find.byKey(const ValueKey('home.retry')), findsOneWidget);
  });

  testWidgets('failed workspace list shows status, change server returns to connect', (t) async {
    final kv = _onboarded();
    final repo = ConnectionRepository(kv)..save(conn);
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []}, fail: true)));
    await _settle(t);
    expect(find.byType(ReevComposerView), findsNothing);
    await t.tap(find.byKey(const ValueKey('home.changeServer')));
    await _settle(t);
    expect(find.byType(ConnectScreen), findsOneWidget);
    expect(repo.load(), isNull);
  });

  group('change server returns to local mode', () {
    tearDown(() => embeddedStartError.value = null);
    final local = HubConnection(uri: Uri.parse('ws://127.0.0.1:5555'), token: 'local-tok', clientId: 'app-1');

    testWidgets('embedded start works: no relaunch, saved connection cleared, no connect screen', (t) async {
      final repo = ConnectionRepository(_onboarded())..save(conn);
      var starts = 0;
      final uris = <Uri>[];
      await t.pumpWidget(ReevBootstrap(
        repo: repo,
        envFactory: (c) {
          uris.add(c.uri);
          // first (manual) connection fails to list; the local one works
          return _env({
            'workspaces': [
              {'workspacePath': '/work/a', 'label': 'a', 'kind': 'local', 'connectionState': 'online'},
            ],
          }, fail: c.uri == conn.uri)(c);
        },
        embeddedStarter: () async {
          starts++;
          return local;
        },
      ));
      await _settle(t);
      expect(find.byKey(const ValueKey('home.changeServer')), findsOneWidget);
      await t.tap(find.byKey(const ValueKey('home.changeServer')));
      await _settle(t);
      expect(starts, 1);
      expect(repo.load(), isNull);
      expect(find.byType(ConnectScreen), findsNothing);
      expect(uris.last, local.uri);
      expect(find.byType(ReevComposerView), findsOneWidget);
    });

    testWidgets('embedded start fails: failed panel with the reason, not the old connection', (t) async {
      final repo = ConnectionRepository(_onboarded())..save(conn);
      await t.pumpWidget(ReevBootstrap(
        repo: repo,
        envFactory: _env(const {'workspaces': []}, fail: true),
        embeddedStarter: () async {
          embeddedStartError.value = 'hub did not become ready within 20s';
          return null;
        },
      ));
      await _settle(t);
      await t.tap(find.byKey(const ValueKey('home.changeServer')));
      await _settle(t);
      expect(find.byType(RuntimeStartFailedPanel), findsOneWidget);
      // The reason is kept, one tap away: it is never the message itself.
      await t.tap(find.byKey(const Key('runtime-details-toggle')));
      await t.pump();
      expect(find.text('hub did not become ready within 20s'), findsOneWidget);
      expect(repo.load(), isNull);
    });
  });

  group('StateSessionController permissions', () {
    final pending = [
      {
        'interactionId': 'i1',
        'kind': 'permission',
        'anchorRowId': null,
        'createdAt': 1,
        'payload': {
          'kind': 'permission',
          'toolName': 'Edit',
          'summary': 'Edit app.py',
          'detail': '/work/a',
          'options': [
            {'optionId': 'allowOnce', 'label': 'Allow once', 'kind': 'allowOnce'},
            {'optionId': 'deny', 'label': 'Deny', 'kind': 'deny'},
          ],
          'fullAccessOption': {'optionId': 'fullAccess', 'label': 'Full access'},
        },
      },
      {
        'interactionId': 'i2',
        'kind': 'userInput',
        'createdAt': 2,
        'payload': {'kind': 'userInput', 'prompt': 'x', 'sensitive': true},
      },
    ];

    test('first permission maps to the dock prompt, userInput is skipped', () {
      final c = StateSessionController(
          sessionId: 's', loadOlderFn: () async {}, stopFn: () async {});
      final p = c.permissionPrompt(pending.cast<Map<String, dynamic>>())!;
      expect(p.id, 'i1');
      expect(p.subject, 'Edit app.py');
      expect(p.options.map((o) => o.id), ['allowOnce', 'deny', 'fullAccess']);
    });

    test('engine shape: riskLevel + "title: detail" reason, no allow_session', () {
      final c = StateSessionController(
          sessionId: 's', loadOlderFn: () async {}, stopFn: () async {});
      final p = c.permissionPrompt([
        {
          'interactionId': 'perm-7',
          'kind': 'permission',
          'createdAt': 1,
          'payload': {
            'kind': 'permission',
            'toolName': 'Bash',
            'riskLevel': 'high',
            'reason': 'Run command: rm -rf build',
            'options': [
              {'optionId': 'allow_once', 'label': 'Allow once', 'kind': 'allow_once'},
              {'optionId': 'deny', 'label': 'Deny', 'kind': 'deny'},
            ],
          },
        }
      ])!;
      expect(p.risk, PermissionRisk.high);
      expect(p.subject, 'Run command');
      expect(p.detail, 'rm -rf build');
      expect(p.options.map((o) => o.id), ['allow_once', 'deny']);
    });

    test('dockDetail: short single line only, capped at 80', () {
      expect(dockDetail('/work/a'), '/work/a');
      expect(dockDetail('a\nb'), isNull);
      expect(dockDetail('{"cmd":"x"}'), isNull);
      expect(dockDetail('[1]'), isNull);
      expect(dockDetail(null), isNull);
      expect(dockDetail(List.filled(80, 'a').join()), hasLength(80));
      final long = dockDetail(List.filled(81, 'a').join())!;
      expect(long, hasLength(80));
      expect(long.endsWith('\u2026'), isTrue);
    });

    test('answer goes through resolveFn with the typed interaction', () async {
      String? gotOption;
      String? gotId;
      final c = StateSessionController(
        sessionId: 's',
        loadOlderFn: () async {},
        stopFn: () async {},
        resolveFn: (i, o, text) async {
          gotId = i.interactionId;
          gotOption = o;
        },
      );
      c.permissionPrompt(pending.cast<Map<String, dynamic>>());
      await c.answerPermission('i1', 'deny');
      expect([gotId, gotOption], ['i1', 'deny']);
      await c.answerPermission('unknown', 'deny'); // stale prompt: no call
      expect(gotId, 'i1');
    });
  });

  group('failed embedded start', () {
    tearDown(() => embeddedStartError.value = null);

    testWidgets('never adopts the saved connection; shows reason, Retry restarts', (t) async {
      embeddedStartError.value = 'UnsatisfiedLinkError: libreev.so';
      final repo = ConnectionRepository(_onboarded())..save(conn);
      var starts = 0;
      await t.pumpWidget(ReevBootstrap(
        repo: repo,
        envFactory: _env(const {'workspaces': []}),
        embeddedStarter: () async {
          starts++;
          return null;
        },
      ));
      await _settle(t);
      expect(find.byType(RuntimeStartFailedPanel), findsOneWidget);
      expect(find.byType(ConnectScreen), findsOneWidget);
      await t.tap(find.byKey(const Key('runtime-details-toggle')));
      await t.pump();
      expect(find.text('UnsatisfiedLinkError: libreev.so'), findsOneWidget);
      await t.tap(find.byKey(const Key('runtime-retry')));
      await _settle(t);
      expect(starts, 1);
      // still failed: the saved connection was NOT adopted
      expect(find.byType(RuntimeStartFailedPanel), findsOneWidget);
    });

    testWidgets('Reset asks first; confirm wipes, clears saved connection, restarts', (t) async {
      embeddedStartError.value = 'boom';
      final repo = ConnectionRepository(_onboarded())..save(conn);
      var resets = 0, starts = 0;
      await t.pumpWidget(ReevBootstrap(
        repo: repo,
        envFactory: _env(const {'workspaces': []}),
        embeddedStarter: () async {
          starts++;
          embeddedStartError.value = null;
          return conn;
        },
        embeddedReset: () async {
          resets++;
          return true;
        },
      ));
      await _settle(t);
      await t.tap(find.byKey(const Key('runtime-reset')));
      await _settle(t);
      expect(resets, 0); // confirm dialog first
      expect(find.byType(AlertDialog), findsOneWidget);
      await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.byType(TextButton)).last);
      await _settle(t);
      expect(resets, 1);
      expect(starts, 1);
      expect(repo.load(), isNull);
      expect(find.byType(RuntimeStartFailedPanel), findsNothing);
    });

    testWidgets('Cancel in the confirm dialog resets nothing', (t) async {
      embeddedStartError.value = 'boom';
      var resets = 0;
      await t.pumpWidget(ReevBootstrap(
        repo: ConnectionRepository(_onboarded()),
        envFactory: _env(const {'workspaces': []}),
        embeddedStarter: () async => null,
        embeddedReset: () async {
          resets++;
          return true;
        },
      ));
      await _settle(t);
      await t.tap(find.byKey(const Key('runtime-reset')));
      await _settle(t);
      await t.tap(find.descendant(of: find.byType(AlertDialog), matching: find.byType(TextButton)).first);
      await _settle(t);
      expect(resets, 0);
    });
  });
}
