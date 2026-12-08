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

  /// Live children: the directory's Running section.
  List<SubagentRunData> get running =>
      [for (final r in runs) if (!r.isEnded) r];

  /// Finished children: the directory's Ended section. The hub returns live
  /// and ended rows in one list with no cursor, so this is the whole set; the
  /// reference's show-more button has nothing to page and is not rendered.
  List<SubagentRunData> get ended => [for (final r in runs) if (r.isEnded) r];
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
    this.sessionId = '',
    this.wireStatus = '',
    this.parentSessionId = '',
    this.phase = '',
    this.queueLength,
    this.atMs,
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

  /// Engine `childSessionId` for this run: what opens the child's chat. Comes
  /// from the lifecycle push (the run report is not guaranteed to carry it).
  /// Empty means the row has no open action rather than a dead one.
  final String sessionId;

  /// The run report's own status string (`running`, `pending`, `stopping`,
  /// `stopped`, `handedOff`, `done`, `failed`). [state] is the design enum the
  /// full page uses and folds `pending` into running; the directory keeps the
  /// raw string so a waiting child is not shown as running.
  final String wireStatus;

  /// The session that spawned this run. Empty when the run report omits it.
  final String parentSessionId;

  /// Live per-child phase from the engine's `state/updated` for this child's
  /// session (engine.rs:3183 builds it for every session, children included).
  final String phase;

  /// Live queued-message count for this child, same source as [phase].
  final int? queueLength;

  /// Last lifecycle/`state/updated` stamp in epoch millis, for the row's
  /// relative time. Null when no stamp was seen.
  final int? atMs;

  /// A child whose run has finished. The directory splits its two sections on
  /// this, client-side: the hub returns live and ended rows together and has
  /// no cursor (subagent_runs.rs:173, rpc.rs:1365).
  ///
  /// `lost` is terminal: the child is gone without a terminal report (process
  /// died, session dropped). A user stop is `stopped` and arrives as
  /// `subagent.finished` with a cancelled flag, not as a status word, so there
  /// is deliberately no `cancelled` member here: it would be a status with no
  /// producer. A value missing from this set does not just misplace the row, it
  /// keeps a dead child in the Running section with a live Stop button on it.
  bool get isEnded => const {
        'stopped',
        'done',
        'failed',
        'lost',
        'handedOff',
        'handed_off',
      }.contains(wireStatus);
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

/// A wire stamp as epoch millis: the engine may hand a number, a numeric
/// string, or an ISO instant. Values below 1e12 are read as seconds.
int? _epochMs(Object? v) {
  if (v is num) {
    final n = v.toInt();
    if (n <= 0) return null;
    return n < 1000000000000 ? n * 1000 : n;
  }
  if (v is String && v.isNotEmpty) {
    final n = int.tryParse(v);
    if (n != null) return _epochMs(n);
    return DateTime.tryParse(v)?.millisecondsSinceEpoch;
  }
  return null;
}

List<Object?> _asList(Object? v) => v is List ? v : const [];

/// `subagent.started` on the parent's event stream: the other place the
/// engine hands out `childSessionId`, with the run's description as its title.
bool isSubagentStartedEvent(ReevEvent e) =>
    e.name == 'subagent.started' || isHubBroadcastEvent(e, 'subagent', 'started');

/// Engine `state/updated` for one session, children included. The engine
/// builds `{sessionId, status, phase, mode, model, pendingModel, queueLength}`
/// and sends it through the single global notify (engine.rs:3183-3192), so
/// there is no per-session subscription: the same host event carries every
/// session's state and the directory keys it by childSessionId.
bool isStateUpdatedEvent(ReevEvent e) {
  if (e.name == 'state/updated') return true;
  final p = e.payload;
  if (p is! Map) return false;
  return p['event'] == 'state/updated';
}

/// One lifecycle record, read tolerantly: the push may arrive as the event
/// payload itself or wrapped in `notification`/`data`.
Map<String, Object?> subagentLifecyclePayload(ReevEvent e) {
  final p = _asMap(e.payload);
  for (final key in const ['notification', 'data', 'event']) {
    final inner = _asMap(p[key]);
    if (inner.isNotEmpty) return inner;
  }
  return p;
}

class SubagentRunsController extends Notifier<SubagentRunsState> {
  StreamSubscription<Object?>? _sub;

  /// runId -> childSessionId, and runId -> title. The title arrives on the
  /// start event and is empty on the finish event, so the first non-empty one
  /// wins and is kept for the life of the session.
  final Map<String, String> _childByRun = {};
  final Map<String, String> _titleByRun = {};

  /// Per-child live state from `state/updated`, keyed by childSessionId. Kept
  /// beside the run report so a phase change repaints the row without a
  /// round-trip to the hub.
  final Map<String, String> _phaseByChild = {};
  final Map<String, int> _queueByChild = {};
  final Map<String, int> _atByChild = {};

  /// The last run report as the hub returned it, so a live `state/updated`
  /// can rebuild the rows in place instead of re-listing.
  List<Map<String, Object?>> _raw = const [];

  /// Keep what the lifecycle push tells us. Returns true when the run list can
  /// now say something it could not before (a new child id or title).
  bool _remember(ReevEvent e) {
    final m = subagentLifecyclePayload(e);
    final runId = '${m['runId'] ?? ''}';
    final child = '${m['childSessionId'] ?? ''}';
    final title = '${m['title'] ?? m['description'] ?? ''}';
    final at = _epochMs(m['at']);
    if (child.isNotEmpty && at != null) _atByChild[child] = at;
    var changed = false;
    if (runId.isNotEmpty) {
      if (child.isNotEmpty && _childByRun[runId] != child) {
        _childByRun[runId] = child;
        changed = true;
      }
      if (title.isNotEmpty && _titleByRun[runId] != title) {
        _titleByRun[runId] = title;
        changed = true;
      }
    }
    return changed;
  }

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
        _sub = t.client.events.listen(handleEvent);
        ref.onDispose(() => _sub?.cancel());
      }
    } on UnimplementedError {
      // Tests/fixtures without a WS transport.
    }
    unawaited(refresh());
    return const SubagentRunsState();
  }

  HostRpc? get _rpc => ref.read(hostRpcProvider);

  /// One event off the hub socket. Public so the event mapping is testable
  /// without a live socket.
  void handleEvent(ReevEvent e) {
    // A child's live state changes its row in place; it does not change which
    // runs exist, so it never costs a list round-trip.
    if (isStateUpdatedEvent(e) && _rememberState(e)) {
      _rebuild();
      return;
    }
    if (isSubagentLifecycleEvent(e) || isSubagentStartedEvent(e)) {
      // Remember the child id and title first, so the refresh below can label
      // and open the run even when the run report omits them.
      _remember(e);
      unawaited(refresh());
      return;
    }
    if (isHubBroadcastEvent(e, 'state', 'subagent-runs') ||
        isHubBroadcastEvent(e, 'subagent', 'progress') ||
        isHubBroadcastEvent(e, 'subagent', 'directive')) {
      unawaited(refresh());
    }
  }

  Future<void> refresh() async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      final listRes = _asMap(await rpc('host/subagent-runs/list', const {}));
      // policyGet answers `{"policy": {...}}` - an envelope, and the service's
      // own test reads `["policy"]` (subagent_runs.rs:25). Reading the three
      // fields straight off the top level gave null for all of them, so the
      // editor showed the app's defaults and a saved threshold read back as 40.
      // Unwrap the same way the list handler does on the line above.
      final raw = _asMap(await rpc('host/subagent-runs/policyGet', const {}));
      final polRes = _asMap(raw['policy'] ?? raw);
      // Live and ended rows come back together with no cursor
      // (subagent_runs.rs:173, rpc.rs:1365): the directory splits them itself.
      _raw = [for (final e in _asList(listRes['runs'] ?? listRes)) _asMap(e)];
      final policy = ReevSubagentPolicy(
        thresholdPct: (polRes['thresholdPct'] as num?)?.round() ?? 40,
        action: _policyAction(polRes['action'] as String?),
        // The service's stored default depth is 1 (subagent_runs.rs:63), not
        // the app's own 3: after the unwrap this should never fire, and it has
        // to be right the day it does.
        maxDepth: (polRes['maxDepth'] as num?)?.round() ?? 1,
      );
      state = _stateFrom(_raw, policy);
    } catch (_) {
      state = SubagentRunsState(
          view: ReevViewState.error, runs: state.runs, policy: state.policy);
    }
  }

  SubagentRunsState _stateFrom(
      List<Map<String, Object?>> raw, ReevSubagentPolicy policy) {
    final runs = [for (final m in raw) _rowFrom(m)];
    return SubagentRunsState(
        view: runs.isEmpty ? ReevViewState.empty : ReevViewState.content,
        runs: runs,
        policy: policy);
  }

  SubagentRunData _rowFrom(Map<String, Object?> m) {
    final runId = '${m['id'] ?? ''}';
    final name = '${m['name'] ?? ''}';
    final child = '${m['childSessionId'] ?? _childByRun[runId] ?? ''}';
    final wire = '${m['state'] ?? ''}';
    return SubagentRunData(
      id: runId,
      // The run report is not guaranteed to carry a title; the lifecycle
      // start event does, so it wins when the report is empty.
      name: name.isNotEmpty ? name : (_titleByRun[runId] ?? runId),
      sessionId: child,
      state: _runState(wire),
      wireStatus: wire,
      parentSessionId: '${m['parentSessionId'] ?? ''}',
      phase: _phaseByChild[child] ?? '',
      queueLength: _queueByChild[child],
      atMs: _atByChild[child] ??
          _epochMs(m['updatedAt'] ?? m['endedAt'] ?? m['startedAt']),
      contextPct: (m['contextPct'] as num?)?.round() ?? 0,
      tokens: (m['tokens'] as num?)?.round() ?? 0,
      depth: (m['depth'] as num?)?.round() ?? 1,
      costLabel: '${m['costLabel'] ?? ''}',
      turns: (m['turns'] as num?)?.round() ?? 0,
      updatedLabel: '${m['updatedLabel'] ?? ''}',
      overrideLabel: m['overrideLabel'] as String?,
    );
  }

  /// Repaint the rows from the report already in hand: a live `state/updated`
  /// changes a row's phase or queue, not the set of runs.
  void _rebuild() {
    if (_raw.isEmpty) return;
    state = _stateFrom(_raw, state.policy);
  }

  /// Keep one child's live phase and queue length. Returns true when a row can
  /// now say something it could not before.
  bool _rememberState(ReevEvent e) {
    final m = subagentLifecyclePayload(e);
    final sid = '${m['sessionId'] ?? m['childSessionId'] ?? ''}';
    if (sid.isEmpty) return false;
    var changed = false;
    final phase = '${m['phase'] ?? ''}';
    if (phase.isNotEmpty && _phaseByChild[sid] != phase) {
      _phaseByChild[sid] = phase;
      changed = true;
    }
    final q = (m['queueLength'] as num?)?.round();
    if (q != null && _queueByChild[sid] != q) {
      _queueByChild[sid] = q;
      changed = true;
    }
    final at = _epochMs(m['at'] ?? m['updatedAt']);
    if (at != null && _atByChild[sid] != at) {
      _atByChild[sid] = at;
      changed = true;
    }
    return changed;
  }

  Future<void> stop(String id) async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      // The stop handler reads `runId` and rejects a missing key (rpc.rs:1367),
      // so a payload keyed `id` never reached the store.
      await rpc('host/subagent-runs/stop', {'runId': id});
    } finally {
      unawaited(refresh());
    }
  }

  /// Stops the child behind [childSessionId] through `subagent/cancel`
  /// (rpc.rs:286), keyed by the session the directory row displays rather
  /// than the run. Stop is not instant: it marks the child stopping and the
  /// child's next report ends it, so the row keeps showing the run until the
  /// lifecycle push says otherwise.
  Future<void> stopChild(String childSessionId) async {
    final rpc = _rpc;
    if (rpc == null || childSessionId.isEmpty) return;
    try {
      await rpc('subagent/cancel', {'childSessionId': childSessionId});
    } finally {
      unawaited(refresh());
    }
  }

  Future<void> handoff(String id) async {
    final rpc = _rpc;
    if (rpc == null) return;
    try {
      // The service reads `runId` (reev-extensions rpc.rs:1494). A payload
      // keyed `id` is accepted by the transport and then finds no run, so the
      // call looks sent and does nothing - the same defect stop had three
      // lines up, fixed there and missed here.
      await rpc('host/subagent-runs/handoff', {'runId': id});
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
      formatPercent: (p) => percentRun(formatCount(p)),
      formatNumber: (n) => formatCount(n),
    );
