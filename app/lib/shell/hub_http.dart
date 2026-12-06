import 'dart:convert';
import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// The hub's HTTP API and its WS transport share one loopback listener, so the
/// HTTP base is the transport's own uri with the ws scheme swapped. Nothing
/// here reaches the network: the listener is 127.0.0.1 (see the supervisor's
/// HOST const) and the bearer token is the same per-launch one the socket uses.
Uri hubHttpBase(Uri wsUri) =>
    wsUri.replace(scheme: wsUri.scheme == 'wss' ? 'https' : 'http');

/// The one loopback POST helper. Every hub HTTP call goes through this rather
/// than each feature rolling its own client, token header and timeout.
///
/// Returns the decoded JSON object on a 200, and null for any other outcome
/// (no connection, non-200, unparseable body, timeout). A null is "the hub did
/// not confirm", which callers render as absence rather than as an error box.
class HubHttp {
  HubHttp(this.base, this.token,
      {this.timeout = const Duration(seconds: 10)});

  final Uri base;
  final String token;
  final Duration timeout;

  Future<Map<String, dynamic>?> postJson(
      String path, Map<String, Object?> body) async {
    final client = HttpClient()..connectionTimeout = timeout;
    try {
      final req = await client.postUrl(base.replace(path: path)).timeout(timeout);
      req.headers.set(HttpHeaders.authorizationHeader, 'Bearer $token');
      req.headers.contentType = ContentType.json;
      req.add(utf8.encode(jsonEncode(body)));
      final res = await req.close().timeout(timeout);
      final text = await utf8.decodeStream(res).timeout(timeout);
      if (res.statusCode != 200) return null;
      final v = jsonDecode(text);
      return v is Map ? v.cast<String, dynamic>() : null;
    } catch (_) {
      return null;
    } finally {
      client.close(force: true);
    }
  }
}

/// Null until a live WS transport exists (tests and fixtures have none), which
/// is what lets a caller treat "no hub" as "nothing to render".
final hubHttpProvider = Provider<HubHttp?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  if (t is! rs.ReevWsConversationTransport) return null;
  final cfg = t.client.config;
  return HubHttp(hubHttpBase(cfg.uri), cfg.token);
});
