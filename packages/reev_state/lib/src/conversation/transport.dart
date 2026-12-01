import 'models.dart';

class SubscribeAck {
  const SubscribeAck(this.subscriptionId, {this.mode = 'snapshot'});
  final String subscriptionId;

  /// 'snapshot' | 'resume'
  final String mode;
}

/// Conversation topic transport (implemented over WebSocket/JSON by Rust FFI
/// or a Dart socket client; faked in tests).
abstract class ConversationTransport {
  /// Subscribes to `conversation/<sessionId>`. [sinceSeq] asks for resume.
  /// Frames for the subscription are pushed to [onFrame] (may arrive before
  /// the returned future completes).
  Future<SubscribeAck> subscribe(
    String sessionId, {
    int? sinceSeq,
    bool forceSnapshot = false,
    required void Function(String subscriptionId, ConversationFrame frame) onFrame,
  });
  Future<void> unsubscribe(String subscriptionId);

  /// Same-subscription recovery (ask server to re-send from watermark).
  Future<void> recover(String subscriptionId, {required int fromSeq});

  Future<List<Row>> rowsRange(String sessionId, {required int beforeRowId, required int limit});
}


enum TransportSignalKind { connectionLost, contentRejected }

/// Out-of-band transport event for a subscription (not a frame).
class TransportSignal {
  const TransportSignal(this.kind, {this.subscriptionId, this.message = ''});
  final TransportSignalKind kind;
  final String? subscriptionId;
  final String message;
}

/// Optional capability: transports that can lose their socket or hit a terminal content fault
/// outside a `subscribe` call implement this so the repository can react (backoff / error).
abstract class SignalingTransport {
  Stream<TransportSignal> get signals;
}
