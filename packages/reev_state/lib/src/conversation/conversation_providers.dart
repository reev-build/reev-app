import 'package:riverpod/riverpod.dart';

import '../core/scheduler.dart';
import 'conversation_repository.dart';
import 'models.dart';
import 'transport.dart';

final clockProvider = Provider<Clock>((ref) => const SystemClock());

/// Overridden at app start with the real WebSocket transport.
final conversationTransportProvider = Provider<ConversationTransport>(
    (ref) => throw UnimplementedError('override conversationTransportProvider'));

/// One instance per open session; autoDispose closes the subscription (rule 7).
final conversationProvider = NotifierProvider.autoDispose
    .family<ConversationController, ConversationState, String>(ConversationController.new);

class ConversationController extends AutoDisposeFamilyNotifier<ConversationState, String> {
  // Not `final`: the notifier instance persists across rebuilds (watched
  // transport/clock swap), so build() reassigns; ref.onDispose below closes
  // the previous repository before the new assignment lands.
  late ConversationRepository repo;

  @override
  ConversationState build(String sessionId) {
    repo = ConversationRepository(
      sessionId: sessionId,
      transport: ref.watch(conversationTransportProvider),
      clock: ref.watch(clockProvider),
      onState: (s) => state = s,
    );
    ref.onDispose(() => repo.close());
    Future.microtask(repo.connect);
    return const ConversationState();
  }

  Future<void> retry() => repo.retry();
  Future<void> loadOlder() => repo.loadOlder();
  void markCommandPending(String commandId, String type) => repo.markCommandPending(
      OptimisticCommand(commandId, type, ref.read(clockProvider).nowMs()));
  void expectAcceptedInput(String commandId) => repo.expectAcceptedInputProjection(commandId);
  void settleCommand(String commandId) => repo.settleCommand(commandId);

  /// Local running-state clear after a stop command timed out; see
  /// [ConversationRepository.markStoppedLocally].
  void markStoppedLocally() => repo.markStoppedLocally();

  /// [ConversationRepository.clearLastError].
  void clearLastError() => repo.clearLastError();
}

