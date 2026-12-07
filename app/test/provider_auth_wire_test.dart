import 'dart:async';
import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/provider_auth.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

/// A socket that answers like the hub, so the sign-in controller is exercised through the app's
/// own proto encoding (`ReevWsClient` -> `{"id","method","params"}`) instead of a fake `HostRpc`
/// that agrees with whatever shape the caller sends.
///
/// The rule this fake carries is the host's argument-array decoder
/// (reev-protocol/src/services_backend.rs:10-21): `[]`, `null`, `{"args": [...]}` and `{}` are
/// accepted, any other object is refused with `proto.invalidPayload: params must be an argument
/// array` before the handler. `provider.auth.chatgpt` is an `FnChannel` on top of it
/// (reev-hub/src/lib.rs:254) whose handler reads its options from the first element.
class _FakeHubSocket implements WsChannel {
  final frames = <Map<String, dynamic>>[];
  final raw = <String>[];
  final _ctl = StreamController<String>();

  /// Whether the browser-side authorization has landed in the engine, i.e. what `poll` reports.
  bool signedInOnHost = true;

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
        return;
      case 'v4/initialize':
        _ok(id, {'ok': true, 'clientId': 'c1', 'protocolVersion': 3});
        return;
      case 'v4/ping':
        _ok(id, {'serverTime': 1});
        return;
    }
    final args = _argsOf(m['params']);
    if (args == null) {
      _err(id, 'proto.invalidPayload', 'params must be an argument array');
      return;
    }
    switch (method) {
      case 'host/provider.auth.chatgpt/begin':
        _ok(id, {
          'authorizeUrl': 'https://auth.example/x',
          'state': 's',
          'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          'expiresInSec': 600,
          'loopback': true,
        });
      case 'host/provider.auth.chatgpt/poll':
        final opts = args.isEmpty ? const <String, Object?>{} : args.first;
        expect((opts as Map)['state'], 's');
        _ok(id, {'status': signedInOnHost ? 'done' : 'pending'});
      case 'host/provider.auth.chatgpt/status':
        _ok(id, {
          'signedIn': signedInOnHost,
          'email': signedInOnHost ? 'a@b.c' : null,
          'planUsageGranted': signedInOnHost,
          'pending': <String, Object?>{},
        });
      case 'host/provider.auth.chatgpt/signOut':
        _ok(id, {'signedIn': false});
      default:
        _err(id, 'fault.service.unknownCommand', method);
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

  void _ok(Object? id, Object? result) => _ctl.add(jsonEncode({'id': id, 'result': result}));

  void _err(Object? id, String code, String message) =>
      _ctl.add(jsonEncode({'id': id, 'error': {'code': code, 'message': message}}));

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

ProviderContainer _container(ReevWsConversationTransport transport) {
  final c = ProviderContainer(overrides: [
    conversationTransportProvider.overrideWithValue(transport),
  ]);
  addTearDown(c.dispose);
  return c;
}

void main() {
  test('a finished sign-in reaches the app over the real transport, params as an array', () async {
    final (client, socket) = await _connected();
    addTearDown(client.dispose);
    final c = _container(ReevWsConversationTransport(client));
    final ctl = c.read(chatGptAuthProvider.notifier);

    await ctl.begin();
    // What the app does when it comes back to the foreground with the flow pending.
    await ctl.resumeCheck();

    // The engine said done and the app believes it: this is the step that used to be lost.
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.success);
    expect(s.signedIn, isTrue);
    expect(s.email, 'a@b.c');

    final frame = socket.frames.lastWhere((m) => m['method'] == 'host/provider.auth.chatgpt/poll');
    expect(frame['params'], isA<List>());
    expect(frame['params'], [
      {'state': 's'}
    ]);
    expect(socket.raw.lastWhere((r) => r.contains('chatgpt/poll')),
        contains('"params":[{"state":"s"}]'));
    ctl.cancelFlow();
  });

  test('the object payload the controller used to poll with is refused by the host rule', () async {
    final (client, _) = await _connected();
    addTearDown(client.dispose);
    final transport = ReevWsConversationTransport(client);

    // `_pollOnce` wraps this call in `catch (_) { // Transient: stay pending. }`, which is why the
    // refusal never reached the screen: the poll loop kept retrying a refused request every second
    // until the flow deadline, while `status` (an empty params, accepted) at startup is what
    // finally reported the sign-in.
    await expectLater(
      transport.call('host/provider.auth.chatgpt/poll', {'state': 's'}),
      throwsA(isA<TransportError>().having((e) => e.message, 'message',
          'proto.invalidPayload: params must be an argument array')),
    );
  });
}
