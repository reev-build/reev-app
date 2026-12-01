/// Minimal socket abstraction so the client runs under fake sockets in unit tests and under
/// dart:io (see `package:reev_state/reev_ws_io.dart`) in the app and in end-to-end tests.
abstract class WsChannel {
  /// Inbound text messages. Completes (done) when the socket closes.
  Stream<String> get messages;
  void send(String text);
  Future<void> close();
}

/// Open a socket. [headers] carry `Authorization: Bearer <token>` (never a URL token).
/// Throws on connect failure; [WsUpgradeRejected] when the server refused the upgrade.
typedef WsConnector = Future<WsChannel> Function(Uri uri, Map<String, String> headers);

class WsUpgradeRejected implements Exception {
  const WsUpgradeRejected(this.message, [this.status]);
  final String message;
  final int? status;
  @override
  String toString() => 'WsUpgradeRejected($status, $message)';
}
