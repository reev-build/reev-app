import 'dart:async';

import 'package:riverpod/riverpod.dart';

import '../core/workspace_key.dart';
import 'nav_history.dart';

// ---------- (a) task runtime ----------

enum TaskStatus { idle, running, waiting, error, ended }

class TaskUsage {
  const TaskUsage(
      {required this.used,
      required this.size,
      this.costAmount,
      this.costCurrency,
      this.cacheHitRate,
      this.source});
  final int used, size;

  /// Where [used] came from on the wire: `provider` when the provider counted
  /// the last request, `estimate` when a compaction replaced that count with
  /// the engine's own estimate of the rewritten view, null when the host sent
  /// no label. Anything other than `provider` reads as an estimate downstream.
  final String? source;

  /// Average cache hit rate as a 0..1 ratio, or null when the provider has not
  /// reported cache usage. Null is unknown, not 0%.
  final double? cacheHitRate;
  final double? costAmount;
  final String? costCurrency;
  double get fraction => size <= 0 ? 0 : (used / size).clamp(0.0, 1.0);
}

class TaskRuntime {
  const TaskRuntime({
    this.status = TaskStatus.idle,
    this.error,
    this.provider,
    this.contextWindow,
    this.usage,
    this.apiRetry,
    this.modelSwitchStage = 'idle',
    this.modelSwitchRequestId,
  });
  final TaskStatus status;
  final String? error;
  final String? provider;
  final int? contextWindow;
  final TaskUsage? usage;
  final Map<String, dynamic>? apiRetry;
  final String modelSwitchStage;
  final String? modelSwitchRequestId;
  bool get modelSwitchPending => modelSwitchRequestId != null;

  TaskRuntime copyWith({
    TaskStatus? status,
    Object? error = _k,
    String? provider,
    Object? contextWindow = _k,
    Object? usage = _k,
    Object? apiRetry = _k,
    String? modelSwitchStage,
    Object? modelSwitchRequestId = _k,
  }) =>
      TaskRuntime(
        status: status ?? this.status,
        error: identical(error, _k) ? this.error : error as String?,
        provider: provider ?? this.provider,
        contextWindow: identical(contextWindow, _k) ? this.contextWindow : contextWindow as int?,
        usage: identical(usage, _k) ? this.usage : usage as TaskUsage?,
        apiRetry: identical(apiRetry, _k) ? this.apiRetry : apiRetry as Map<String, dynamic>?,
        modelSwitchStage: modelSwitchStage ?? this.modelSwitchStage,
        modelSwitchRequestId:
            identical(modelSwitchRequestId, _k) ? this.modelSwitchRequestId : modelSwitchRequestId as String?,
      );
}

const Object _k = Object();

class TaskKey {
  const TaskKey(this.workspace, this.taskId);
  final WorkspaceKey workspace;
  final String taskId;
  @override
  bool operator ==(Object o) => o is TaskKey && o.workspace == workspace && o.taskId == taskId;
  @override
  int get hashCode => Object.hash(workspace, taskId);
}

final taskRuntimeProvider =
    NotifierProvider.autoDispose.family<TaskRuntimeNotifier, TaskRuntime, TaskKey>(
        TaskRuntimeNotifier.new);

class TaskRuntimeNotifier extends AutoDisposeFamilyNotifier<TaskRuntime, TaskKey> {
  @override
  TaskRuntime build(TaskKey arg) => const TaskRuntime();
  void setStatus(TaskStatus s, {String? error}) =>
      state = state.copyWith(status: s, error: s == TaskStatus.error ? error : null);
  void setUsage(TaskUsage? u) => state = state.copyWith(usage: u);
  void setContextWindow(int? w) => state = state.copyWith(contextWindow: w);
  void setApiRetry(Map<String, dynamic>? r) => state = state.copyWith(apiRetry: r);
  void startModelSwitch(String requestId) =>
      state = state.copyWith(modelSwitchRequestId: requestId, modelSwitchStage: 'requested');
  void updateModelSwitchStage(String requestId, String stage) {
    if (state.modelSwitchRequestId != requestId) return; // stale request guard
    state = state.copyWith(modelSwitchStage: stage);
  }

  void finishModelSwitch(String requestId) {
    if (state.modelSwitchRequestId != requestId) return;
    state = state.copyWith(modelSwitchRequestId: null, modelSwitchStage: 'idle');
  }
}

// ---------- (b) pending interventions (permission, elicitation, hook review) ----------

class PendingInterventions {
  const PendingInterventions({
    this.permissions = const {},
    this.elicitations = const {},
    this.elicitationDrafts = const {},
    this.hookReviews = const [],
  });
  // taskId -> FIFO queue of requests (request maps carry `requestId`)
  final Map<String, List<Map<String, dynamic>>> permissions;
  final Map<String, List<Map<String, dynamic>>> elicitations;
  // requestId -> {questionIndex, drafts{qid:{selectedValues,customAnswer}}}
  final Map<String, Map<String, dynamic>> elicitationDrafts;
  final List<Map<String, dynamic>> hookReviews;

  Map<String, dynamic>? headPermission(String taskId) => permissions[taskId]?.firstOrNull;
  Map<String, dynamic>? headElicitation(String taskId) => elicitations[taskId]?.firstOrNull;
  int get totalPending =>
      permissions.values.fold<int>(0, (a, l) => a + l.length) +
      elicitations.values.fold<int>(0, (a, l) => a + l.length) +
      hookReviews.length;

  PendingInterventions copyWith({
    Map<String, List<Map<String, dynamic>>>? permissions,
    Map<String, List<Map<String, dynamic>>>? elicitations,
    Map<String, Map<String, dynamic>>? elicitationDrafts,
    List<Map<String, dynamic>>? hookReviews,
  }) =>
      PendingInterventions(
        permissions: permissions ?? this.permissions,
        elicitations: elicitations ?? this.elicitations,
        elicitationDrafts: elicitationDrafts ?? this.elicitationDrafts,
        hookReviews: hookReviews ?? this.hookReviews,
      );
}

final pendingInterventionsProvider =
    NotifierProvider.family<PendingInterventionsNotifier, PendingInterventions, WorkspaceKey>(
        PendingInterventionsNotifier.new);

class PendingInterventionsNotifier extends FamilyNotifier<PendingInterventions, WorkspaceKey> {
  @override
  PendingInterventions build(WorkspaceKey arg) => const PendingInterventions();

  Map<String, List<Map<String, dynamic>>> _enqueue(
      Map<String, List<Map<String, dynamic>>> m, String taskId, Map<String, dynamic> req) {
    final l = m[taskId] ?? const [];
    // dedupe by requestId: server may re-push the same pending request
    if (l.any((r) => r['requestId'] == req['requestId'])) return m;
    return {...m, taskId: [...l, req]};
  }

  Map<String, List<Map<String, dynamic>>> _dequeue(
      Map<String, List<Map<String, dynamic>>> m, String taskId, String requestId) {
    final l = m[taskId];
    if (l == null) return m;
    final n = l.where((r) => r['requestId'] != requestId).toList();
    final out = {...m};
    if (n.isEmpty) {
      out.remove(taskId);
    } else {
      out[taskId] = n;
    }
    return out;
  }

  void addPermission(String taskId, Map<String, dynamic> req) =>
      state = state.copyWith(permissions: _enqueue(state.permissions, taskId, req));
  void removePermission(String taskId, String requestId) =>
      state = state.copyWith(permissions: _dequeue(state.permissions, taskId, requestId));
  void addElicitation(String taskId, Map<String, dynamic> req) =>
      state = state.copyWith(elicitations: _enqueue(state.elicitations, taskId, req));
  void removeElicitation(String taskId, String requestId) {
    final d = {...state.elicitationDrafts}..remove(requestId); // draft dies with request
    state = state.copyWith(
        elicitations: _dequeue(state.elicitations, taskId, requestId), elicitationDrafts: d);
  }

  void setElicitationDraft(String requestId, Map<String, dynamic> draft) => state =
      state.copyWith(elicitationDrafts: {...state.elicitationDrafts, requestId: draft});

  void addHookReview(Map<String, dynamic> r) {
    if (state.hookReviews.any((x) => x['reviewId'] == r['reviewId'])) return;
    state = state.copyWith(hookReviews: [...state.hookReviews, r]);
  }

  void removeHookReview(String reviewId) => state = state.copyWith(
      hookReviews: state.hookReviews.where((x) => x['reviewId'] != reviewId).toList());

  /// Task deleted: drop everything queued for it.
  void clearTask(String taskId) {
    final reqIds = <String>{
      ...?state.permissions[taskId]?.map((r) => r['requestId'] as String),
      ...?state.elicitations[taskId]?.map((r) => r['requestId'] as String),
    };
    state = state.copyWith(
      permissions: {...state.permissions}..remove(taskId),
      elicitations: {...state.elicitations}..remove(taskId),
      elicitationDrafts: {...state.elicitationDrafts}..removeWhere((k, _) => reqIds.contains(k)),
    );
  }
}

// ---------- (c) active task ----------

final activeTaskProvider =
    NotifierProvider.family<ActiveTaskNotifier, String?, WorkspaceKey>(ActiveTaskNotifier.new);

class ActiveTaskNotifier extends FamilyNotifier<String?, WorkspaceKey> {
  @override
  String? build(WorkspaceKey arg) => null;
  void set(String? taskId) {
    if (state == taskId) return;
    state = taskId;
    if (taskId != null) {
      ref.read(taskNavHistoryProvider.notifier).push(TaskNavEntry(arg.path, taskId,
          arg.identity.isEmpty ? null : arg.identity));
    }
  }
}

// ---------- (d) nav history ----------

final taskNavHistoryProvider =
    NotifierProvider<TaskNavHistoryNotifier, NavHistory>(TaskNavHistoryNotifier.new);

class TaskNavHistoryNotifier extends Notifier<NavHistory> {
  @override
  NavHistory build() => const NavHistory();
  void push(NavEntry e) => state = state.push(e);
  NavEntry? goBack() {
    final r = state.back();
    if (r == null) return null;
    state = r.$1;
    return r.$2;
  }

  NavEntry? goForward() {
    final r = state.forward();
    if (r == null) return null;
    state = r.$1;
    return r.$2;
  }

  void removeTask(String id) => state = state.removeTask(id);
}

// ---------- (e) one-shot composer / timeline commands (events, not flags) ----------

class ComposerInsert {
  const ComposerInsert(this.text, {this.mention, this.mode = 'replace'});
  final String text;
  final Map<String, dynamic>? mention;

  /// replace | prepend-if-missing
  final String mode;
}

class ComposerCommandBus {
  final _insert = StreamController<ComposerInsert>.broadcast();
  final _bottom = StreamController<String>.broadcast();
  Stream<ComposerInsert> get inserts => _insert.stream;
  Stream<String> get timelineBottom => _bottom.stream;
  void requestInsert(ComposerInsert i) => _insert.add(i);
  void requestTimelineBottom(String taskId) => _bottom.add(taskId);
  void dispose() {
    _insert.close();
    _bottom.close();
  }
}

final composerCommandBusProvider = Provider<ComposerCommandBus>((ref) {
  final b = ComposerCommandBus();
  ref.onDispose(b.dispose);
  return b;
});

// ---------- (f) workspace config ----------

class WorkspaceConfig {
  const WorkspaceConfig({
    this.initStatus = 'idle',
    this.initError,
    this.initAttempts = 0,
    this.configOptions,
    this.configOptionsStatus = 'idle',
    this.slashCommands = const [],
    this.currentModeId,
    this.selectedProvider,
  });
  final String initStatus; // idle | initializing | ready | error
  final String? initError;
  final int initAttempts;
  final List<Map<String, dynamic>>? configOptions;
  final String configOptionsStatus; // idle | loading | ready | error
  final List<Map<String, dynamic>> slashCommands;
  final String? currentModeId;
  final String? selectedProvider;

  WorkspaceConfig copyWith({
    String? initStatus,
    Object? initError = _k,
    int? initAttempts,
    List<Map<String, dynamic>>? configOptions,
    String? configOptionsStatus,
    List<Map<String, dynamic>>? slashCommands,
    Object? currentModeId = _k,
    String? selectedProvider,
  }) =>
      WorkspaceConfig(
        initStatus: initStatus ?? this.initStatus,
        initError: identical(initError, _k) ? this.initError : initError as String?,
        initAttempts: initAttempts ?? this.initAttempts,
        configOptions: configOptions ?? this.configOptions,
        configOptionsStatus: configOptionsStatus ?? this.configOptionsStatus,
        slashCommands: slashCommands ?? this.slashCommands,
        currentModeId: identical(currentModeId, _k) ? this.currentModeId : currentModeId as String?,
        selectedProvider: selectedProvider ?? this.selectedProvider,
      );
}

final workspaceConfigProvider =
    NotifierProvider.family<WorkspaceConfigNotifier, WorkspaceConfig, WorkspaceKey>(
        WorkspaceConfigNotifier.new);

class WorkspaceConfigNotifier extends FamilyNotifier<WorkspaceConfig, WorkspaceKey> {
  @override
  WorkspaceConfig build(WorkspaceKey arg) => const WorkspaceConfig();
  void setInit(String status, {String? error}) => state = state.copyWith(
      initStatus: status,
      initError: status == 'error' ? error : null,
      initAttempts: status == 'initializing' ? state.initAttempts + 1 : state.initAttempts);
  void setConfigOptions(List<Map<String, dynamic>> o) =>
      state = state.copyWith(configOptions: o, configOptionsStatus: 'ready');
  void setConfigOptionsStatus(String s) => state = state.copyWith(configOptionsStatus: s);
  void setSlashCommands(List<Map<String, dynamic>> c) => state = state.copyWith(slashCommands: c);
  void setMode(String? id) => state = state.copyWith(currentModeId: id);
  void setProvider(String p) => state = state.copyWith(selectedProvider: p);
}
