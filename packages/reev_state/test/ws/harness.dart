import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:reev_state/reev_state.dart';
import 'package:reev_state/reev_ws_io.dart';

/// Spawns the Rust v4 server example (`dart_e2e_server`) and exposes its control + log channel.
/// REEV_E2E_SERVER=/path/to/target/debug/examples/dart_e2e_server
class RustServer {
  RustServer._(this.proc, this.port, this.token);
  final Process proc;
  final int port;
  final String token;
  final List<Map<String, dynamic>> logs = [];

  static String? get binary => Platform.environment['REEV_E2E_SERVER'];

  static Future<RustServer> start() async {
    final proc = await Process.start(binary!, []);
    final ready = Completer<Map<String, dynamic>>();
    final logs = <Map<String, dynamic>>[];
    proc.stdout.transform(utf8.decoder).transform(const LineSplitter()).listen((l) {
      if (l.startsWith('READY ')) {
        ready.complete(jsonDecode(l.substring(6)) as Map<String, dynamic>);
      } else if (l.startsWith('LOG ')) {
        logs.add({...jsonDecode(l.substring(4)) as Map<String, dynamic>, '_at': DateTime.now().millisecondsSinceEpoch});
      }
    });
    proc.stderr.transform(utf8.decoder).listen((e) => stderr.write('[server] $e'));
    final r = await ready.future.timeout(const Duration(seconds: 10));
    final s = RustServer._(proc, r['port'] as int, r['token'] as String);
    s.logs.addAll(logs);
    // keep appending
    proc.stdout; // already listened; share list
    s._src = logs;
    return s;
  }

  late List<Map<String, dynamic>> _src;
  List<Map<String, dynamic>> get log => _src;

  void ctl(Map<String, dynamic> c) => proc.stdin.writeln(jsonEncode(c));

  Iterable<Map<String, dynamic>> events(String ev) => log.where((l) => l['ev'] == ev);

  Future<void> stop() async {
    proc.kill();
    await proc.exitCode;
  }

  ReevWsConfig config({String? clientId, String? token, int? versionOverride, String? origin}) =>
      ReevWsConfig(
        uri: Uri.parse('ws://127.0.0.1:$port/ws'),
        token: token ?? this.token,
        clientId: clientId ?? 'dart-e2e',
        origin: origin,
        protocolVersionOverride: versionOverride,
      );

  ReevWsClient client({String? clientId, String? token, int? versionOverride}) =>
      ReevWsClient(config(clientId: clientId, token: token, versionOverride: versionOverride),
          connector: ioWsConnector);
}

Future<T> waitFor<T>(T? Function() f, {Duration timeout = const Duration(seconds: 10), String what = 'condition'}) async {
  final end = DateTime.now().add(timeout);
  while (DateTime.now().isBefore(end)) {
    final v = f();
    if (v != null && v != false) return v;
    await Future<void>.delayed(const Duration(milliseconds: 10));
  }
  throw TimeoutException('timed out waiting for $what');
}

/// Repository + transport over a live socket with the real clock.
class Rig {
  Rig(this.server, this.sessionId, {String clientId = 'dart-e2e'}) {
    client = server.client(clientId: clientId);
    transport = ReevWsConversationTransport(client);
    repo = ConversationRepository(
      sessionId: sessionId,
      transport: transport,
      clock: const SystemClock(),
      onState: (s) {
        state = s;
        history.add(s.status);
      },
    );
  }
  final RustServer server;
  final String sessionId;
  late final ReevWsClient client;
  late final ReevWsConversationTransport transport;
  late final ConversationRepository repo;
  ConversationState state = const ConversationState();
  final List<ConversationStatus> history = [];

  String get row1Text => (repo.state.snapshot?.rows.window.firstWhere((r) => rowId(r) == 1)['text'] ?? '') as String;
  int get seq => repo.state.snapshot?.seq ?? -1;

  Future<void> dispose() async {
    await repo.close();
    await transport.dispose();
    await client.dispose();
  }
}
