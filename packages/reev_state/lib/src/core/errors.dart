/// Typed transport errors replace the web's brand-name string matching
/// (conversationProjectionStore.isRuntimeRecycleError). Rust sends [code];
/// [TransportError.fromMessage] keeps the legacy string forms working so
/// older CLIs and the golden transcripts still classify correctly.
enum TransportErrorKind { runtimeRecycled, contentRejected, runtimeUnavailable, other }

class TransportError implements Exception {
  const TransportError(this.kind, [this.message = '']);
  final TransportErrorKind kind;
  final String message;

  static const _recycleMarkers = [
    'fault.subscription.runtimeRestarted',
    'fault.websocket.connectionClosed',
    'Reev agent transport closed',
    'ZCode agent transport closed',
    'Reev Protocol client disposed',
    'Reev Protocol client is disposed',
    'Reev Agent runtime is not running',
  ];

  factory TransportError.fromMessage(String m) {
    if (m.contains('SUBSCRIPTION_CONTENT_REJECTED')) {
      return TransportError(TransportErrorKind.contentRejected, m);
    }
    if (_recycleMarkers.any(m.contains)) {
      return TransportError(TransportErrorKind.runtimeRecycled, m);
    }
    return TransportError(TransportErrorKind.other, m);
  }

  factory TransportError.from(Object e) =>
      e is TransportError ? e : TransportError.fromMessage(e.toString());

  bool get isRuntimeRecycle => kind == TransportErrorKind.runtimeRecycled;
  bool get isContentFault => kind == TransportErrorKind.contentRejected;
  @override
  String toString() => 'TransportError($kind, $message)';
}
