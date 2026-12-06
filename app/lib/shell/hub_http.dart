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
/// A reply from the hub, status included.
///
/// The status is the point: a 400 is the route refusing a value and saying why
/// in its body, a 503 is no route at all. A helper that collapses both into
/// null forces every caller to guess which happened.
class HubJsonReply {
  const HubJsonReply(this.status, this.body);

  /// 0 when the request never got an answer (no listener, timeout, bad body).
  final int status;
  final Map<String, dynamic>? body;

  bool get ok => status == 200 && body != null;
}

class HubHttp {
  HubHttp(this.base, this.token,
      {this.timeout = const Duration(seconds: 10)});

  final Uri base;
  final String token;
  final Duration timeout;

  /// The one request path. [getJson] and [postJson] are this with the old
  /// "200 or null" rule on top, kept for their existing callers.
  Future<HubJsonReply> send(String method, String path,
      [Map<String, Object?>? body]) async {
    final client = HttpClient()..connectionTimeout = timeout;
    try {
      final req = await (method == 'GET'
              ? client.getUrl(base.replace(path: path))
              : client.postUrl(base.replace(path: path)))
          .timeout(timeout);
      req.headers.set(HttpHeaders.authorizationHeader, 'Bearer $token');
      if (body != null) {
        req.headers.contentType = ContentType.json;
        req.add(utf8.encode(jsonEncode(body)));
      }
      final res = await req.close().timeout(timeout);
      final text = await utf8.decodeStream(res).timeout(timeout);
      Map<String, dynamic>? decoded;
      try {
        final v = jsonDecode(text);
        if (v is Map) decoded = v.cast<String, dynamic>();
      } catch (_) {
        // A body that is not JSON is a reply with no body, not a transport
        // failure: the status still says what happened.
      }
      return HubJsonReply(res.statusCode, decoded);
    } catch (_) {
      return const HubJsonReply(0, null);
    } finally {
      client.close(force: true);
    }
  }

  /// The same contract as [postJson], for the routes that read with a GET.
  Future<Map<String, dynamic>?> getJson(String path) async {
    final r = await send('GET', path);
    return r.ok ? r.body : null;
  }

  Future<Map<String, dynamic>?> postJson(
      String path, Map<String, Object?> body) async {
    final r = await send('POST', path, body);
    return r.ok ? r.body : null;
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
