import 'dart:async';
import 'dart:convert';
import 'dart:math';

import '../conversation/models.dart' show Row;
import '../core/errors.dart';
import '../core/scheduler.dart';
import 'ws_channel.dart';

const protocolVersion = 3;
const wsPingIntervalMs = 15000;
const wsPongTimeoutMs = 45000;
const maxWsMessageBytes = 1024 * 1024;

class ReevWsConfig {
  const ReevWsConfig({
    required this.uri,
    required this.token,
    required this.clientId,
    this.appVersion = '4',
    this.clientKind = 'mobileApp',
    this.origin,
    this.requestTimeout = const Duration(seconds: 15),
    this.pingInterval = const Duration(milliseconds: wsPingIntervalMs),
    this.pongTimeout = const Duration(milliseconds: wsPongTimeoutMs),
    this.protocolVersionOverride,
  });
  final Uri uri;
  final String token;
  final String clientId;
  final String appVersion;
  final String clientKind;

  /// Sent as the Origin header when set (must be on the server allow-list).
  final String? origin;
  final Duration requestTimeout, pingInterval, pongTimeout;

  /// Test hook: speak a different protocol version in clientHello (version-mismatch path).
  final int? protocolVersionOverride;
}

/// JSON-RPC style error answered by the server.
class ReevRpcError implements Exception {
  const ReevRpcError(this.code, this.message, [this.data]);
  final String code;
  final String message;
  final Object? data;
  @override
  String toString() => 'ReevRpcError($code: $message)';
}

/// `fault.connection.versionMismatch`: never retried; the UI shows "update the app".
class ReevVersionMismatch extends TransportError {
  ReevVersionMismatch(this.supportedVersions, {this.serverVersion})
      : super(TransportErrorKind.other,
            'fault.connection.versionMismatch: server speaks $supportedVersions (client $protocolVersion)');
  final List<int> supportedVersions;
  final int? serverVersion;
}

class ReevInvalidHello extends TransportError {
  ReevInvalidHello(String m) : super(TransportErrorKind.other, 'fault.connection.invalidHello: $m');
}

TransportError _closed([String why = '']) => TransportError(
    TransportErrorKind.runtimeRecycled,
    'fault.websocket.connectionClosed${why.isEmpty ? '' : ': $why'}');

class ServerHello {
  ServerHello(this.connectionId, this.clientMode, this.capabilities);
  final String connectionId, clientMode;
  final Map<String, dynamic> capabilities;
}

/// Port of `check_server_hello`: version first (so an old client gets a typed mismatch, not a
/// parse error), then schema refinements.
ServerHello checkServerHello(Object? raw) {
  if (raw is! Map) throw ReevInvalidHello('hello is not an object');
  final v = raw['protocolVersion'];
  if (v is! int) throw ReevInvalidHello('protocolVersion missing');
  if (v != protocolVersion) throw ReevVersionMismatch(const [protocolVersion], serverVersion: v);
  if (raw['kind'] != 'hello') throw ReevInvalidHello('kind');
  final mode = raw['clientMode'], profile = raw['deliveryProfile'];
  final want = mode == 'desktop-continuous' ? 'continuous' : 'replayable';
  if (mode is! String || !const {'desktop-continuous', 'web-remote-replayable'}.contains(mode)) {
    throw ReevInvalidHello('clientMode');
  }
  if (profile != want) throw ReevInvalidHello('clientMode and deliveryProfile must match');
  final cid = raw['connectionId'];
  if (cid is! String || cid.isEmpty || cid.runes.length > 256) {
    throw ReevInvalidHello('connectionId must be 1..=256 chars');
  }
  if (raw['capabilities'] is! Map) throw ReevInvalidHello('capabilities');
  return ServerHello(cid, mode, (raw['capabilities'] as Map).cast<String, dynamic>());
}

class ReevEvent {
  const ReevEvent(this.name, this.payload);
  final String name;
  final Object? payload;
}

enum ReevConnectionState { disconnected, connecting, ready }

/// WebSocket JSON client: bearer-token upgrade, `v4/hello` -> `v4/initialize`, request/response
/// correlation, server events, heartbeat. One socket; reconnect policy belongs to the
/// subscribers (the repository's 250/1000/3000/8000 backoff), so a lost socket fails every
/// pending request with `fault.websocket.connectionClosed` and is only re-opened on demand.
class ReevWsClient {
  ReevWsClient(this.config, {WsConnector? connector, this.clock = const SystemClock()})
      : _connector = connector ?? (throw ArgumentError('pass a WsConnector (ioWsConnector from reev_ws_io.dart)'));

  final ReevWsConfig config;
  final Clock clock;
  final WsConnector _connector;

  WsChannel? _ch;
  StreamSubscription<String>? _sub;
  Future<void>? _connecting;
  ReevConnectionState _state = ReevConnectionState.disconnected;
  ServerHello? hello;
  int _nextId = 1;
  int connectionSerial = 0;
  int connectAttempts = 0;
  bool _disposed = false;
  final Map<int, Completer<Object?>> _pending = {};
  final _events = StreamController<ReevEvent>.broadcast(sync: true);
  final _lost = StreamController<String>.broadcast(sync: true);
  final _stateCtl = StreamController<ReevConnectionState>.broadcast(sync: true);
  Timer? _pingTimer;

  ReevConnectionState get state => _state;
  bool get isReady => _state == ReevConnectionState.ready;
  Stream<ReevEvent> get events => _events.stream;

  /// Fires once per lost *ready* connection, with the reason.
  Stream<String> get connectionLost => _lost.stream;
  Stream<ReevConnectionState> get stateChanges => _stateCtl.stream;

  void _setState(ReevConnectionState s) {
    if (_state == s) return;
    _state = s;
    if (!_stateCtl.isClosed) _stateCtl.add(s);
  }

  /// Single flight connect + handshake. Throws [TransportError] (recycle on socket failure,
  /// non-retryable [ReevVersionMismatch] / [ReevInvalidHello] / upgrade rejection).
  Future<void> ensureConnected() {
    if (_disposed) return Future.error(_closed('client disposed'));
    if (isReady) return Future.value();
    return _connecting ??= _connect().whenComplete(() => _connecting = null);
  }

  Future<void> _connect() async {
    _setState(ReevConnectionState.connecting);
    connectAttempts++;
    final headers = {
      'Authorization': 'Bearer ${config.token}',
      if (config.origin != null) 'Origin': config.origin!,
    };
    WsChannel ch;
    try {
      ch = await _connector(config.uri, headers);
    } on WsUpgradeRejected catch (e) {
      _setState(ReevConnectionState.disconnected);
      throw TransportError(TransportErrorKind.other,
          'fault.websocket.upgradeRejected: ${e.status ?? ''} ${e.message}'.trim());
    } catch (e) {
      _setState(ReevConnectionState.disconnected);
      throw _closed('connect failed: $e');
    }
    final serial = ++connectionSerial;
    _ch = ch;
    _sub = ch.messages.listen(
      (t) => _onMessage(serial, t),
      onError: (Object e) => _onClosed(serial, 'socket error: $e'),
      onDone: () => _onClosed(serial, 'socket closed'),
    );
    try {
      final h = await _rawRequest('v4/hello', const <String, dynamic>{});
      hello = checkServerHello(h);
      try {
        await _rawRequest('v4/initialize', {
          'kind': 'clientHello',
          'protocolVersion': config.protocolVersionOverride ?? protocolVersion,
          'clientId': config.clientId,
          'clientKind': config.clientKind,
          'appVersion': config.appVersion,
          'capabilities': {'workflowRunDeltas': true, 'historyFirst': true},
        });
      } on ReevRpcError catch (e) {
        throw _handshakeError(e);
      }
    } catch (e) {
      await _teardown(serial, notify: false);
      _setState(ReevConnectionState.disconnected);
      if (e is TransportError) rethrow;
      if (e is ReevRpcError) throw _handshakeError(e);
      throw _closed('handshake failed: $e');
    }
    if (_ch != ch) throw _closed('closed during handshake');
    _setState(ReevConnectionState.ready);
    _schedulePing(serial);
  }

  TransportError _handshakeError(ReevRpcError e) {
    if (e.code == 'fault.connection.versionMismatch') {
      final d = e.data;
      final sv = d is Map && d['supportedVersions'] is List
          ? (d['supportedVersions'] as List).whereType<int>().toList()
          : <int>[];
      return ReevVersionMismatch(sv);
    }
    return ReevInvalidHello('${e.code}: ${e.message}');
  }

  void _schedulePing(int serial) {
    _pingTimer?.cancel();
    _pingTimer = clock.after(config.pingInterval, () async {
      if (serial != connectionSerial || !isReady) return;
      try {
        await _rawRequest('v4/ping', const <String, dynamic>{}, timeout: config.pongTimeout);
        _schedulePing(serial);
      } catch (e) {
        await _teardown(serial, reason: 'ping failed: $e');
      }
    });
  }

  /// delta-46 triage (REMOVE after diagnosis): logcat truncates lines at
  /// ~1066 chars; chunk long payloads under 900 chars with part markers.
  static void _diagChunks(String prefix, String text) {
    const cap = 900;
    if (prefix.length + text.length <= cap) {
      // ignore: avoid_print
      print('$prefix$text');
      return;
    }
    final parts = (prefix.length + text.length) ~/ (cap - 12) + 1;
    var rest = '$prefix$text';
    for (var i = 1; rest.isNotEmpty; i++) {
      final n = rest.length > cap - 12 ? cap - 12 : rest.length;
      // ignore: avoid_print
      print('reev.ws [$i/$parts] ${rest.substring(0, n)}');
      rest = rest.substring(n);
    }
  }

  void _onMessage(int serial, String text) {
    if (serial != connectionSerial) return;
    // delta-46 triage: conversation frames in full (chunked); others capped.
    if (text.contains('v4/conversation/frame')) {
      _diagChunks('reev.ws inbound ', text);
    } else {
      // ignore: avoid_print
      print('reev.ws inbound ${text.length > 220 ? text.substring(0, 220) : text}');
    }
    final Object? m;
    try {
      m = jsonDecode(text);
    } on FormatException {
      return;
    }
    if (m is! Map) return;
    if (m.containsKey('event')) {
      if (!_events.isClosed) _events.add(ReevEvent(m['event'] as String, m['payload']));
      return;
    }
    final id = m['id'];
    if (id is! int) return;
    final c = _pending.remove(id);
    if (c == null) return;
    if (m['error'] is Map) {
      final e = (m['error'] as Map);
      c.completeError(ReevRpcError('${e['code']}', '${e['message']}', e['data']));
    } else {
      c.complete(m['result']);
    }
  }

  void _onClosed(int serial, String why) {
    if (serial != connectionSerial) return;
    _teardown(serial, reason: why);
  }

  Future<void> _teardown(int serial, {String reason = '', bool notify = true}) async {
    if (serial != connectionSerial || _ch == null) return;
    final ch = _ch!;
    final wasReady = isReady;
    _ch = null;
    connectionSerial++; // invalidate callbacks of this socket
    _pingTimer?.cancel();
    hello = wasReady ? hello : null;
    final err = _closed(reason);
    for (final c in _pending.values.toList()) {
      if (!c.isCompleted) c.completeError(err);
    }
    _pending.clear();
    final s = _sub;
    _sub = null;
    _setState(ReevConnectionState.disconnected);
    if (wasReady && notify && !_lost.isClosed) _lost.add(reason);
    unawaited(s?.cancel());
    await ch.close();
  }

  Future<Object?> _rawRequest(String method, Map<String, dynamic> params, {Duration? timeout}) {
    final ch = _ch;
    if (ch == null) return Future.error(_closed('not connected'));
    final id = _nextId++;
    final c = Completer<Object?>();
    _pending[id] = c;
    final text = jsonEncode({'id': id, 'method': method, 'params': params});
    if (utf8.encode(text).length > maxWsMessageBytes) {
      _pending.remove(id);
      return Future.error(const TransportError(TransportErrorKind.other, 'proto.messageTooLarge'));
    }
    // delta-46 triage (REMOVE after diagnosis): logcat truncates lines at
    // ~1066 chars, so payloads go out chunked under 900.
    _diagChunks('reev.ws outbound id=$id method=$method ', text);
    ch.send(text);
    final t = timeout ?? config.requestTimeout;
    final timer = clock.after(t, () {
      if (_pending.remove(id) != null && !c.isCompleted) {
        c.completeError(TransportError(TransportErrorKind.runtimeRecycled,
            'fault.websocket.connectionClosed: request $method timed out'));
      }
    });
    return c.future.whenComplete(timer.cancel);
  }

  /// Send a request on the ready connection. Never auto-retried and never reconnects by
  /// itself: a request lost with its socket fails with `fault.websocket.connectionClosed`.
  Future<Object?> request(String method, Map<String, dynamic> params) {
    if (!isReady) return Future.error(_closed('not connected'));
    return _rawRequest(method, params);
  }

  /// Test/ops hook: drop the socket as if the network failed.
  Future<void> dropForTest() => _teardown(connectionSerial, reason: 'dropped');

  Future<void> dispose() async {
    if (_disposed) return;
    _disposed = true;
    await _teardown(connectionSerial, reason: 'client disposed', notify: false);
    await _events.close();
    await _lost.close();
    await _stateCtl.close();
  }
}

/// Random command id (not a uuid library dependency).
String newCommandId([Random? r]) {
  final rnd = r ?? Random.secure();
  final b = List<int>.generate(12, (_) => rnd.nextInt(256));
  return 'cmd-${b.map((x) => x.toRadixString(16).padLeft(2, '0')).join()}';
}

typedef Rows = List<Row>;
