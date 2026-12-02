import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

import 'host_services.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;

/// Session model switching (overlay49, Main 2026-12-02). Channel `session`:
/// - setModel {providerId, modelId, clientSwitchId?, propagateToSubagents?}
///   -> {session, modelSwitch}
/// - modelState {clientSwitchSeq?} -> {active, pending, switchSeq, running}
/// - cancelModelSwitch {switchId?} -> cancelled
/// Events: model.switchQueued / switchApplied(boundary, cacheReset) /
/// switchFailed / switchCancelled / switchSuperseded; state/updated also
/// carries pendingModel. UI shows pending vs active and offers
/// cancel-pending.

class ModelSwitchState {
  const ModelSwitchState({
    this.active,
    this.pending,
    this.switchSeq = 0,
    this.running = false,
    this.busy = false,
    this.lastError,
  });

  /// Active model label (or id when no label is known).
  final String? active;

  /// Pending model label: applies at the next boundary; cancellable.
  final String? pending;
  final int switchSeq;
  final bool running;
  final bool busy;
  final String? lastError;

  ModelSwitchState copy({
    String? active,
    String? pending,
    int? switchSeq,
    bool? running,
    bool? busy,
    String? lastError,
  }) =>
      ModelSwitchState(
        active: active ?? this.active,
        pending: pending ?? this.pending,
        switchSeq: switchSeq ?? this.switchSeq,
        running: running ?? this.running,
        busy: busy ?? this.busy,
        lastError: lastError,
      );
}

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

class ModelSwitchController extends FamilyNotifier<ModelSwitchState, String> {
  StreamSubscription<Object?>? _sub;

  @override
  ModelSwitchState build(String sessionId) {
    ref.onDispose(() => _sub?.cancel());
    try {
      final t = ref.watch(conversationTransportProvider);
      if (t is ReevWsConversationTransport) {
        _sub = t.client.events.listen((e) {
          if (isHubBroadcastEvent(e, 'model', 'switchApplied') ||
              isHubBroadcastEvent(e, 'model', 'switchFailed') ||
              isHubBroadcastEvent(e, 'model', 'switchCancelled') ||
              isHubBroadcastEvent(e, 'model', 'switchSuperseded') ||
              isHubBroadcastEvent(e, 'model', 'switchQueued') ||
              isHubBroadcastEvent(e, 'state', 'updated')) {
            unawaited(refresh());
          }
        });
      }
    } on UnimplementedError {
      // Tests/fixtures without a WS transport.
    }
    // Deferred: refresh reads state, which is illegal during build. A Timer
    // (not a bare Future) so dispose can cancel it: a still-pending zero
    // timer trips the test invariant after the tree is torn down.
    final timer = Timer(Duration.zero, refresh);
    ref.onDispose(timer.cancel);
    return const ModelSwitchState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);

  Future<void> refresh() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final m = _asMap(await rpc('host/session/modelState',
          {'sessionId': arg, 'clientSwitchSeq': state.switchSeq}));
      state = ModelSwitchState(
        active: '${m['active'] ?? state.active ?? ''}',
        pending: m['pending'] as String?,
        switchSeq: (m['switchSeq'] as num?)?.round() ?? state.switchSeq,
        running: m['running'] == true,
      );
    } catch (_) {
      // Method missing / hub unreachable: keep the last known state.
    }
  }

  /// Switch the session model. [propagate] mirrors the user's choice to
  /// subagents (their own overrides still win).
  Future<bool> switchModel(String providerId, String modelId,
      {required bool propagate}) async {
    final rpc = _rpc;
    if (rpc == null) return false;
    state = state.copy(busy: true);
    try {
      final m = _asMap(await rpc('host/session/setModel', {
        'sessionId': arg,
        'providerId': providerId,
        'modelId': modelId,
        'propagateToSubagents': propagate,
        'clientSwitchId': 'sw-${state.switchSeq + 1}',
      }));
      final sw = _asMap(m['modelSwitch']);
      final sess = _asMap(m['session']);
      // A queued switch shows as pending until model.switchApplied.
      state = state.copy(
        busy: false,
        active: '${sess['model'] ?? state.active ?? ''}',
        pending: sw['pending'] as String? ?? modelId,
        switchSeq:
            (sw['switchSeq'] as num?)?.round() ?? (state.switchSeq + 1),
      );
      return true;
    } catch (e) {
      state = state.copy(busy: false, lastError: '$e');
      return false;
    }
  }

  Future<void> cancelPending() async {
    final rpc = _rpc;
    if (rpc == null || state.pending == null) return;
    try {
      await rpc('host/session/cancelModelSwitch', {'sessionId': arg});
    } catch (_) {
      // Best effort; the refresh below reflects the truth.
    }
    await refresh();
  }
}

final modelSwitchProvider = NotifierProvider.family<ModelSwitchController,
    ModelSwitchState, String>(ModelSwitchController.new);
