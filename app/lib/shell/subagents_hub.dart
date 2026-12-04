// Documented caveats / pins:
//  - An in-flight refresh started by stop/handoff can briefly overwrite an
//    optimistic policy edit with the older server value; it self-corrects on
//    the next broadcast. Accepted, not serialized.
//  - PINNED, NOT PORTED: the reference's per-agent enable toggle
//    (store/subagentsContextStore.ts setEnabled via useSubagents). It is an
//    unused store action with no UI consumer in packages/ui/src. The hub has
//    host/subagents/setEnabled {agentId, enabled} if a consumer ever appears.
import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import 'host_services.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;

/// Subagents page hub wiring (Main 2026-12-02): channel `subagent-runs`
/// with methods list/get/stop/handoff/policyGet/policySet, riding the app's
/// HostRpc as `host/subagent-runs/<method>` with a single object argument.
/// Invalidation broadcasts: `state:subagent-runs`, `subagent.progress`,
/// `subagent.directive`. Per-agent overrides are display-only in v1.

class SubagentRunsState {
  const SubagentRunsState({
    this.view = ReevViewState.loading,
    this.runs = const [],
    this.policy = const ReevSubagentPolicy(),
    this.offline = false,
  });
  final ReevViewState view;
  final List<SubagentRunData> runs;
  final ReevSubagentPolicy policy;
  final bool offline;
}

/// Raw run record as the hub returns it; labels are formatted in the screen
/// where the locale is available.
class SubagentRunData {
  const SubagentRunData({
    required this.id,
    required this.name,
    required this.state,
    required this.contextPct,
    required this.tokens,
    required this.depth,
    required this.costLabel,
    required this.turns,
    required this.updatedLabel,
    this.overrideLabel,
  });
  final String id;
  final String name;
  final ReevRunState state;
  final int contextPct;
  final int tokens;
  final int depth;
  final String costLabel;
  final int turns;
  final String updatedLabel;
  final String? overrideLabel;
}

ReevRunState _runState(String? s) => switch (s) {
      'stopping' => ReevRunState.stopping,
      'stopped' => ReevRunState.stopped,
      'handedOff' || 'handed_off' => ReevRunState.handedOff,
      'done' => ReevRunState.done,
      'failed' => ReevRunState.failed,
      _ => ReevRunState.running,
    };

ReevContextAction _policyAction(String? s) => switch (s) {
      'handoff' => ReevContextAction.handoff,
      'off' => ReevContextAction.off,
      _ => ReevContextAction.compact,
    };

/// Engine push for a subagent's lifecycle: `subagent/lifecycle` with
/// `{parentSessionId, childSessionId, runId, agentType, title, status, ok,
/// reason, at}`, status running -> done / cancelled / stopped / failed /
/// handedOff. A run that starts or ends changes the sidebar list, so both the
/// slash name the engine emits and the channel/event broadcast form count.
bool isSubagentLifecycleEvent(ReevEvent e) =>
    e.name == 'subagent/lifecycle' ||
    isHubBroadcastEvent(e, 'subagent', 'lifecycle');

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

List<Object?> _asList(Object? v) => v is List ? v : const [];

class SubagentRunsController extends Notifier<SubagentRunsState> {
  StreamSubscription<Object?>? _sub;

  @override
  SubagentRunsState build() {
    final rpc = ref.watch(hostRpcProvider);
    _sub?.cancel();
    if (rpc == null) {
      return const SubagentRunsState(
          view: ReevViewState.content, offline: true);
    }
    try {
      final t = ref.watch(conversationTransportProvider);
      if (t is ReevWsConversationTransport) {
        _sub = t.client.events.listen((e) {
          if (isHubBroadcastEvent(e, 'state', 'subagent-runs') ||
              isSubagentLifecycleEvent(e) ||
              isHubBroadcastEvent(e, 'subagent', 'progress') ||
              isHubBroadcastEvent(e, 'subagent', 'directive')) {
            unawaited(refresh());
          }
        });
        ref.onDispose(() => _sub?.cancel());
      }
    } on UnimplementedError {
      // Tests/fixtures without a WS transport.
    }
    unawaited(refresh());
    return const SubagentRunsState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);

  Future<void> refresh() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final listRes = _asMap(await rpc('host/subagent-runs/list', const {}));
      final polRes =
          _asMap(await rpc('host/subagent-runs/policyGet', const {}));
      final runs = _asList(listRes['runs'] ?? listRes).map((e) {
        final m = _asMap(e);
        return SubagentRunData(
          id: '${m['id'] ?? ''}',
          name: '${m['name'] ?? m['id'] ?? ''}',
          state: _runState(m['state'] as String?),
          contextPct: (m['contextPct'] as num?)?.round() ?? 0,
          tokens: (m['tokens'] as num?)?.round() ?? 0,
          depth: (m['depth'] as num?)?.round() ?? 1,
          costLabel: '${m['costLabel'] ?? ''}',
          turns: (m['turns'] as num?)?.round() ?? 0,
          updatedLabel: '${m['updatedLabel'] ?? ''}',
          overrideLabel: m['overrideLabel'] as String?,
        );
      }).toList();
      final policy = ReevSubagentPolicy(
        thresholdPct: (polRes['thresholdPct'] as num?)?.round() ?? 40,
        action: _policyAction(polRes['action'] as String?),
        maxDepth: (polRes['maxDepth'] as num?)?.round() ?? 3,
      );
      state = SubagentRunsState(
          view: runs.isEmpty ? ReevViewState.empty : ReevViewState.content,
          runs: runs,
          policy: policy);
    } catch (_) {
      state = SubagentRunsState(
          view: ReevViewState.error, runs: state.runs, policy: state.policy);
    }
  }

  Future<void> stop(String id) async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      await rpc('host/subagent-runs/stop', {'id': id});
    } finally {
      unawaited(refresh());
    }
  }

  Future<void> handoff(String id) async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      await rpc('host/subagent-runs/handoff', {'id': id});
    } finally {
      unawaited(refresh());
    }
  }

  Future<void> setPolicy(ReevSubagentPolicy p) async {
    final rpc = _rpc;
    if (rpc == null) return;
    state = SubagentRunsState(
        view: state.view, runs: state.runs, policy: p); // optimistic
    try {
      await rpc('host/subagent-runs/policySet', {
        'thresholdPct': p.thresholdPct,
        'action': p.action.name,
        'maxDepth': p.maxDepth,
      });
    } catch (_) {
      unawaited(refresh());
    }
  }
}

final subagentRunsProvider =
    NotifierProvider<SubagentRunsController, SubagentRunsState>(
        SubagentRunsController.new);

/// Labels for [ReevSubagentsPage] from reev_l10n (c8888448). Digits policy
/// (Main 2026-12-02): Western digits + ASCII %, so the callbacks ride
/// formatCount and never the design fixtures' Eastern-digit formatters.
ReevSubagentsLabels subagentsLabels(ReevL10n r) => ReevSubagentsLabels(
      activeTitle: r.subagentsPageActiveTitle,
      settingsTitle: r.subagentsPageSettingsTitle,
      thresholdTitle: r.subagentsPageThresholdTitle,
      thresholdHint: r.subagentsPageThresholdHint,
      actionTitle: r.subagentsPageActionTitle,
      compactTitle: r.subagentsPageCompactTitle,
      compactBody: r.subagentsPageCompactBody,
      handoffTitle: r.subagentsPageHandoffTitle,
      handoffBody: r.subagentsPageHandoffBody,
      offTitle: r.subagentsPageOffTitle,
      offBody: r.subagentsPageOffBody,
      maxDepthTitle: r.subagentsPageMaxDepthTitle,
      maxDepthHint: r.subagentsPageMaxDepthHint,
      decreaseLabel: r.subagentsPageDecrease,
      increaseLabel: r.subagentsPageIncrease,
      stopLabel: r.subagentsPageStop,
      handoffLabel: r.subagentsPageHandoff,
      stopConfirmTitle: r.stopConfirmTitle,
      stopConfirmBody: (runName) => r.stopConfirmBody(runName),
      stopConfirmAction: r.stopConfirmAction,
      stopConfirmCancel: r.stopConfirmCancel,
      contextLabel: r.subagentsPageContextUsed,
      tokensCaption: r.subagentsPageTokens,
      overThreshold: r.subagentsPageOverThreshold,
      stateRunning: r.subagentsPageStateRunning,
      stateStopping: r.subagentsPageStateStopping,
      stateStopped: r.subagentsPageStateStopped,
      stateHandedOff: r.subagentsPageStateHandedOff,
      stateDone: r.subagentsPageStateDone,
      stateFailed: r.subagentsPageStateFailed,
      emptyTitle: r.subagentsPageEmptyTitle,
      errorTitle: r.subagentsPageErrorTitle,
      retryLabel: r.screensRetry,
      offlineLabel: r.subagentsPageOffline,
      formatPercent: (p) => '${formatCount(p)}%',
      formatNumber: (n) => formatCount(n),
    );
