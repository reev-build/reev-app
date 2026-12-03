import 'dart:convert';
import 'dart:math';

import 'package:reev_state/reev_state.dart';

import 'connection.dart';

/// Persists the direct-connect config: server URL, token, optional origin and
/// a generated clientId (stable per install, created on first use).
class ConnectionRepository {
  ConnectionRepository(this._kv, {Random? random, this.embeddedLocal = false}) : _rnd = random ?? Random.secure();

  /// True when this build runs its own hub on loopback (Android embedded). The
  /// local hub binds a NEW random port and token on every start, so a saved
  /// loopback connection can only be a stale local endpoint: it is never used
  /// (dropped on load, never saved). Saved connections are for remote servers.
  final bool embeddedLocal;
  static bool _isLoopback(Uri u) => u.host == '127.0.0.1' || u.host == 'localhost' || u.host == '::1' || u.host == '[::1]';
  final KvStore _kv;
  KvStore get kv => _kv;
  final Random _rnd;
  static const key = 'reev.connection.v1';
  static const clientIdKey = 'reev.clientId.v1';

  String clientId() {
    final existing = _kv.getItem(clientIdKey);
    if (existing != null && existing.isNotEmpty) return existing;
    final bytes = List<int>.generate(16, (_) => _rnd.nextInt(256));
    final id = 'app-${bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join()}';
    _kv.setItem(clientIdKey, id);
    return id;
  }

  HubConnection? load() {
    final raw = _kv.getItem(key);
    if (raw == null) return null;
    try {
      final j = jsonDecode(raw) as Map<String, dynamic>;
      final uri = Uri.parse(j['uri'] as String);
      final token = j['token'] as String;
      if (token.isEmpty) return null;
      if (embeddedLocal && _isLoopback(uri)) {
        _kv.removeItem(key);
        return null;
      }
      return HubConnection(
        uri: uri,
        token: token,
        clientId: clientId(),
        origin: (j['origin'] as String?)?.isEmpty == true ? null : j['origin'] as String?,
      );
    } catch (_) {
      return null;
    }
  }

  void save(HubConnection c) {
    if (embeddedLocal && _isLoopback(c.uri)) return;
    _save(c);
  }

  void _save(HubConnection c) => _kv.setItem(
      key,
      jsonEncode({
        'uri': c.uri.toString(),
        'token': c.token,
        if (c.origin != null) 'origin': c.origin,
      }));

  void clear() => _kv.removeItem(key);
}
