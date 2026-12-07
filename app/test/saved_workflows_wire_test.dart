import 'dart:async';
import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/saved_workflows_hub.dart';
import 'package:reev_app/shell/saved_workflows_section.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

/// A socket that answers the way the hub does, so the section is exercised through the app's own
/// proto encoding (`ReevWsClient` -> `{"id","method","params"}` -> `jsonDecode` here) rather than
/// through a fake `HostRpc` that would agree with whatever shape the caller happens to send.
///
/// The two host rules this fake carries are transcribed from the backend, not invented:
/// - the argument-array decoder `args()` (reev-protocol/src/services_backend.rs:11-21): `[]`,
///   `null`, `{"args": [...]}` and `{}` are accepted; any other object is refused with
///   `proto.invalidPayload: params must be an argument array` before the handler runs.
/// - `workflow/saved` reads its options from the first element and answers
///   `{workflows, invalid}` (reev-android/src/workflow_host.rs:396-447).
class _FakeHubSocket implements WsChannel {
  final frames = <Map<String, dynamic>>[];
  final raw = <String>[];
  final _ctl = StreamController<String>();

  @override
  Stream<String> get messages => _ctl.stream;

  @override
  void send(String text) {
    raw.add(text);
    final m = jsonDecode(text) as Map<String, dynamic>;
    frames.add(m);
    final id = m['id'];
    final method = m['method'] as String;
    switch (method) {
      case 'v4/hello':
        _ok(id, {
          'kind': 'hello',
          'protocolVersion': 3,
          'connectionId': 'c1',
          'clientMode': 'web-remote-replayable',
          'deliveryProfile': 'replayable',
          'serverTime': 1,
          'capabilities': <String, Object?>{},
          'auth': <String, Object?>{},
        });
      case 'v4/initialize':
        _ok(id, {'ok': true, 'clientId': 'c1', 'protocolVersion': 3});
      case 'v4/ping':
        _ok(id, {'serverTime': 1});
      default:
        final args = _argsOf(m['params']);
        if (args == null) {
          _err(id, 'proto.invalidPayload', 'params must be an argument array');
          return;
        }
        switch (method) {
          case 'host/workflow/saved':
            final opts = args.isEmpty ? const <String, Object?>{} : args.first;
            expect((opts as Map)['cwd'], '/w');
            _ok(id, {
              'workflows': [
                {
                  'name': 'nightly',
                  'description': 'Audit the repo',
                  'scope': 'project',
                  'path': '/w/.zcode/workflows/nightly.dwf.ts',
                },
              ],
              'invalid': <Object>[],
            });
          default:
            _err(id, 'fault.service.unknownCommand', method);
        }
    }
  }

  /// `services_backend.rs::args`, verbatim in behaviour.
  List<Object?>? _argsOf(Object? p) {
    if (p == null) return const [];
    if (p is List) return p;
    if (p is Map) {
      final inner = p['args'];
      if (inner is List) return inner;
      if (p.isEmpty) return const [];
    }
    return null;
  }

  void _ok(Object? id, Object? result) =>
      _ctl.add(jsonEncode({'id': id, 'result': result}));

  void _err(Object? id, String code, String message) => _ctl.add(
      jsonEncode({'id': id, 'error': {'code': code, 'message': message}}));

  @override
  Future<void> close() async => _ctl.close();
}

Future<(ReevWsClient, _FakeHubSocket)> _connected() async {
  final socket = _FakeHubSocket();
  final client = ReevWsClient(
    ReevWsConfig(uri: Uri.parse('ws://127.0.0.1:9/hub'), token: 't', clientId: 'c'),
    connector: (uri, headers) async => socket,
  );
  await client.ensureConnected();
  return (client, socket);
}

Widget _app(ReevWsConversationTransport transport) => ProviderScope(
      overrides: [
        conversationTransportProvider.overrideWithValue(transport),
        savedWorkflowsHubOverride,
      ],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const Scaffold(
          body: SavedWorkflowsSection(workspace: WorkspaceKey('/w')),
        ),
      ),
    );

void main() {
  testWidgets('the Saved workflows tab loads over the real transport: params is an array',
      (t) async {
    final (client, socket) = await _connected();
    addTearDown(client.dispose);
    final transport = ReevWsConversationTransport(client);

    await t.pumpWidget(_app(transport));
    await t.pumpAndSettle();

    // The tab, not the error panel the user was shown.
    expect(find.byKey(const Key('saved-workflows-error')), findsNothing);
    expect(find.byKey(const Key('saved-workflows-list')), findsOneWidget);
    expect(find.text('nightly'), findsOneWidget);
    expect(find.text('Audit the repo'), findsOneWidget);

    // The bytes that made it: params is a one-element argument array holding the options object.
    final frame = socket.frames.lastWhere((m) => m['method'] == 'host/workflow/saved');
    expect(frame['params'], isA<List>());
    expect(frame['params'], [
      {'cwd': '/w'}
    ]);
    expect(socket.raw.lastWhere((s) => s.contains('host/workflow/saved')),
        contains('"params":[{"cwd":"/w"}]'));
  });

  testWidgets('the object payload the tab used to send is refused by the host rule it broke',
      (t) async {
    final (client, _) = await _connected();
    addTearDown(client.dispose);
    final transport = ReevWsConversationTransport(client);

    // Exactly what `hostRpcProvider` (`t.call`) encoded before the fix, and exactly the error the
    // screenshot shows: the proto layer refuses it before any workflow data is read.
    await expectLater(
      transport.call('host/workflow/saved', {'cwd': '/w'}),
      throwsA(isA<TransportError>().having((e) => e.message, 'message',
          'proto.invalidPayload: params must be an argument array')),
    );
  });
}
