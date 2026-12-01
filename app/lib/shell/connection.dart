/// Direct-connect settings for the self-hosted Rust hub.
class HubConnection {
  const HubConnection(
      {required this.uri, required this.token, required this.clientId, this.origin});
  final Uri uri;
  final String token;
  final String clientId;
  final String? origin;
}

sealed class ConnectInput {
  const ConnectInput();
}

class ConnectOk extends ConnectInput {
  const ConnectOk(this.uri);
  final Uri uri;
}

/// A link in the original desktop's hosted-relay v2 pairing shape
/// (`...?sid=...`, no token). Not supported in this build.
class ConnectRelayUnsupported extends ConnectInput {
  const ConnectRelayUnsupported();
}

class ConnectInvalid extends ConnectInput {
  const ConnectInvalid(this.reason);
  final String reason;
}

/// Validates the user-entered server URL (ws/wss, or http/https which is
/// mapped to ws/wss). Detects relay-v2 pairing links to give a clear message.
ConnectInput parseServerUrl(String raw) {
  final s = raw.trim();
  if (s.isEmpty) return const ConnectInvalid('empty');
  final u = Uri.tryParse(s);
  if (u == null || !u.hasAuthority) return const ConnectInvalid('not a URL');
  final q = u.queryParameters;
  if (q.containsKey('sid') && !q.containsKey('token') && !q.containsKey('t')) {
    return const ConnectRelayUnsupported();
  }
  final scheme = switch (u.scheme) {
    'ws' || 'wss' => u.scheme,
    'http' => 'ws',
    'https' => 'wss',
    _ => '',
  };
  if (scheme.isEmpty) return const ConnectInvalid('scheme');
  return ConnectOk(u.replace(scheme: scheme));
}
