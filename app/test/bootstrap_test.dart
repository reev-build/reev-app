import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart' show PermissionRisk;
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/bootstrap.dart';
import 'package:reev_app/screens/connect_screen.dart';
import 'package:reev_app/screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_app/shell/connection.dart';
import 'package:reev_app/shell/connection_store.dart';
import 'package:reev_app/shell/services.dart' show activeWorkspaceIdProvider;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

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

Future<void> _settle(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);
  final conn = HubConnection(uri: Uri.parse('ws://h:1'), token: 'tok', clientId: 'app-1');

  testWidgets('no saved connection shows the connect screen', (t) async {
    final repo = ConnectionRepository(MemoryKvStore());
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []})));
    await _settle(t);
    expect(find.byType(ConnectScreen), findsOneWidget);
  });

  testWidgets('saved connection loads workspaces and mounts the home composer', (t) async {
    final kv = MemoryKvStore();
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

  testWidgets('empty workspace list shows status with retry, no composer', (t) async {
    final repo = ConnectionRepository(MemoryKvStore())..save(conn);
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []})));
    await _settle(t);
    expect(find.byType(ReevComposerView), findsNothing);
    expect(find.byKey(const ValueKey('home.retry')), findsOneWidget);
  });

  testWidgets('failed workspace list shows status, change server returns to connect', (t) async {
    final kv = MemoryKvStore();
    final repo = ConnectionRepository(kv)..save(conn);
    await t.pumpWidget(ReevBootstrap(repo: repo, envFactory: _env(const {'workspaces': []}, fail: true)));
    await _settle(t);
    expect(find.byType(ReevComposerView), findsNothing);
    await t.tap(find.byKey(const ValueKey('home.changeServer')));
    await _settle(t);
    expect(find.byType(ConnectScreen), findsOneWidget);
    expect(repo.load(), isNull);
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
}
