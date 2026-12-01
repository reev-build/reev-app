import 'dart:convert';

import 'package:riverpod/riverpod.dart';

import '../core/workspace_key.dart';
import '../prefs/prefs_keys.dart';
import '../prefs/prefs_repository.dart';

typedef TaskMeta = Map<String, dynamic>;

String taskEntityKey(String workspacePath, String taskId) => '$workspacePath\u0000$taskId';

/// What list the UI is looking at. Value-equal so it works as a family arg.
class TaskListDescriptor {
  const TaskListDescriptor(this.workspace,
      {this.pinned = false, this.archived = false, this.query = ''});
  final WorkspaceKey workspace;
  final bool pinned, archived;
  final String query;
  @override
  bool operator ==(Object o) =>
      o is TaskListDescriptor &&
      o.workspace == workspace &&
      o.pinned == pinned &&
      o.archived == archived &&
      o.query == query;
  @override
  int get hashCode => Object.hash(workspace, pinned, archived, query);
}

class TaskPage {
  const TaskPage(this.items, {required this.total, this.hasMore = false});
  final List<TaskMeta> items;
  final int total;
  final bool hasMore;
}

/// Rust list endpoint (single endpoint; the shard protocol is dropped).
abstract class TaskListSource {
  Future<TaskPage> fetch(TaskListDescriptor d, {required int offset, required int limit});
}

final taskListSourceProvider =
    Provider<TaskListSource>((ref) => throw UnimplementedError('override taskListSourceProvider'));

// ---------- normalized entity cache + unread overlay ----------

class TaskMetaState {
  const TaskMetaState({this.byKey = const {}, this.unreadOverlay = const {}});
  final Map<String, TaskMeta> byKey;

  /// entityKey -> unreadAt (null = locally marked read). Separate from the
  /// list so a list refresh never wipes unread marks (tricky behavior 8).
  final Map<String, int?> unreadOverlay;

  bool isUnread(String entityKey) {
    if (unreadOverlay.containsKey(entityKey)) return unreadOverlay[entityKey] != null;
    return byKey[entityKey]?['unreadAt'] != null;
  }
}

final taskMetaProvider =
    NotifierProvider<TaskMetaNotifier, TaskMetaState>(TaskMetaNotifier.new);

class TaskMetaNotifier extends Notifier<TaskMetaState> {
  @override
  TaskMetaState build() => const TaskMetaState();

  void upsert(String workspacePath, TaskMeta t) {
    final k = taskEntityKey(workspacePath, t['taskId'] as String);
    state = TaskMetaState(byKey: {...state.byKey, k: t}, unreadOverlay: state.unreadOverlay);
  }

  void upsertAll(String workspacePath, Iterable<TaskMeta> ts) {
    final m = {...state.byKey};
    for (final t in ts) {
      m[taskEntityKey(workspacePath, t['taskId'] as String)] = t;
    }
    state = TaskMetaState(byKey: m, unreadOverlay: state.unreadOverlay);
  }

  void setUnreadOverlay(String key, int? unreadAt) =>
      state = TaskMetaState(byKey: state.byKey, unreadOverlay: {...state.unreadOverlay, key: unreadAt});

  /// Server caught up with the overlay value -> overlay can go.
  void reconcileUnread(String key, int? serverUnreadAt) {
    if (!state.unreadOverlay.containsKey(key)) return;
    if ((state.unreadOverlay[key] != null) == (serverUnreadAt != null)) {
      state = TaskMetaState(
          byKey: state.byKey, unreadOverlay: {...state.unreadOverlay}..remove(key));
    }
  }

  /// Mutation failed: restore the previous overlay (or none).
  void rollbackUnread(String key, {required bool hadOverlay, int? previous}) {
    final o = {...state.unreadOverlay};
    if (hadOverlay) {
      o[key] = previous;
    } else {
      o.remove(key);
    }
    state = TaskMetaState(byKey: state.byKey, unreadOverlay: o);
  }

  void remove(String key) => state = TaskMetaState(
      byKey: {...state.byKey}..remove(key),
      unreadOverlay: {...state.unreadOverlay}..remove(key));

  void clear() => state = const TaskMetaState();
}

// ---------- list with paging ----------

class TaskListState {
  const TaskListState({
    this.keys = const [],
    this.total = 0,
    this.hasMore = false,
    this.loadingMore = false,
    this.stale = false,
    this.fromSnapshotCache = false,
  });
  final List<String> keys; // entity keys, in server order
  final int total;
  final bool hasMore, loadingMore, stale, fromSnapshotCache;
  TaskListState copyWith(
          {List<String>? keys,
          int? total,
          bool? hasMore,
          bool? loadingMore,
          bool? stale,
          bool? fromSnapshotCache}) =>
      TaskListState(
          keys: keys ?? this.keys,
          total: total ?? this.total,
          hasMore: hasMore ?? this.hasMore,
          loadingMore: loadingMore ?? this.loadingMore,
          stale: stale ?? this.stale,
          fromSnapshotCache: fromSnapshotCache ?? this.fromSnapshotCache);
}

const taskListPageSize = 50;

final taskListProvider = AsyncNotifierProvider.family<TaskListNotifier, TaskListState, TaskListDescriptor>(
    TaskListNotifier.new);

class TaskListNotifier extends FamilyAsyncNotifier<TaskListState, TaskListDescriptor> {
  @override
  Future<TaskListState> build(TaskListDescriptor arg) async {
    final prefs = ref.read(prefsRepositoryProvider);
    final cached = _readSnapshot(prefs, arg);
    if (cached != null) {
      // cold start: show the on-disk snapshot immediately, refresh behind it
      // providers may not write other providers while building
      final items = cached.items;
      Future.microtask(() {
        if (ref.exists(taskMetaProvider)) {
          ref.read(taskMetaProvider.notifier).upsertAll(arg.workspace.path, items);
        }
      });
      state = AsyncData(TaskListState(
          keys: cached.items.map((t) => taskEntityKey(arg.workspace.path, t['taskId'] as String)).toList(),
          total: cached.total,
          hasMore: cached.hasMore,
          stale: true,
          fromSnapshotCache: true));
    }
    return _fetchFirst();
  }

  Future<TaskListState> _fetchFirst() async {
    final page = await ref.read(taskListSourceProvider).fetch(arg, offset: 0, limit: taskListPageSize);
    ref.read(taskMetaProvider.notifier).upsertAll(arg.workspace.path, page.items);
    _writeSnapshot(arg, page);
    return TaskListState(
        keys: page.items.map((t) => taskEntityKey(arg.workspace.path, t['taskId'] as String)).toList(),
        total: page.total,
        hasMore: page.hasMore);
  }

  /// Push event (task created/updated/removed) or pull-to-refresh.
  Future<void> refresh() async {
    final prev = state.valueOrNull;
    if (prev != null) state = AsyncData(prev.copyWith(stale: true));
    state = await AsyncValue.guard(_fetchFirst);
  }

  Future<void> loadMore() async {
    final cur = state.valueOrNull;
    if (cur == null || !cur.hasMore || cur.loadingMore) return;
    state = AsyncData(cur.copyWith(loadingMore: true));
    try {
      final page = await ref
          .read(taskListSourceProvider)
          .fetch(arg, offset: cur.keys.length, limit: taskListPageSize);
      ref.read(taskMetaProvider.notifier).upsertAll(arg.workspace.path, page.items);
      final seen = cur.keys.toSet();
      final add = page.items
          .map((t) => taskEntityKey(arg.workspace.path, t['taskId'] as String))
          .where((k) => !seen.contains(k)); // never duplicate rows on overlap
      state = AsyncData(cur.copyWith(
          keys: [...cur.keys, ...add], total: page.total, hasMore: page.hasMore, loadingMore: false));
    } catch (e, st) {
      state = AsyncData(cur.copyWith(loadingMore: false));
      Error.throwWithStackTrace(e, st);
    }
  }

  /// Single mutation entry point (pin/archive/rename). Optimistic with
  /// rollback when [commit] throws.
  Future<void> applyMutation(String taskId, TaskMeta Function(TaskMeta) change,
      Future<void> Function() commit) async {
    final ws = arg.workspace.path;
    final key = taskEntityKey(ws, taskId);
    final meta = ref.read(taskMetaProvider.notifier);
    final prev = ref.read(taskMetaProvider).byKey[key];
    if (prev == null) return;
    final prevList = state.valueOrNull;
    final next = change(prev);
    meta.upsert(ws, next);
    _reconcileMembership(key, next);
    try {
      await commit();
    } catch (_) {
      meta.upsert(ws, prev);
      if (prevList != null) state = AsyncData(prevList);
      rethrow;
    }
  }

  void _reconcileMembership(String key, TaskMeta next) {
    final cur = state.valueOrNull;
    if (cur == null) return;
    final belongs = (next['archived'] == true) == arg.archived &&
        (arg.pinned ? next['pinned'] == true : true);
    if (!belongs && cur.keys.contains(key)) {
      state = AsyncData(cur.copyWith(
          keys: cur.keys.where((k) => k != key).toList(), total: (cur.total - 1).clamp(0, 1 << 31)));
    }
  }

  void removeTask(String taskId) {
    final key = taskEntityKey(arg.workspace.path, taskId);
    final cur = state.valueOrNull;
    if (cur != null && cur.keys.contains(key)) {
      state = AsyncData(cur.copyWith(
          keys: cur.keys.where((k) => k != key).toList(), total: (cur.total - 1).clamp(0, 1 << 31)));
    }
    ref.read(taskMetaProvider.notifier).remove(key);
  }

  // ---- cold-start snapshot (zcode-task-snapshot-cache:v1) ----

  static String _descKey(TaskListDescriptor d) =>
      '${d.workspace.path}|${d.pinned}|${d.archived}|${d.query}';

  static TaskPage? _readSnapshot(PrefsRepository p, TaskListDescriptor d) {
    final m = p.getJsonMap(PrefsKeys.taskSnapshotCache);
    if (m == null || m['version'] != 1) return null;
    final e = (m['lists'] as Map?)?[_descKey(d)];
    if (e is! Map) return null;
    final items = (e['items'] as List?)?.whereType<Map<String, dynamic>>().toList();
    if (items == null) return null;
    return TaskPage(items, total: (e['total'] as int?) ?? items.length, hasMore: e['hasMore'] == true);
  }

  void _writeSnapshot(TaskListDescriptor d, TaskPage page) {
    final p = ref.read(prefsRepositoryProvider);
    final m = p.getJsonMap(PrefsKeys.taskSnapshotCache);
    final lists = <String, dynamic>{
      if (m != null && m['version'] == 1) ...((m['lists'] as Map?)?.cast<String, dynamic>() ?? {}),
    };
    lists[_descKey(d)] = {'items': page.items, 'total': page.total, 'hasMore': page.hasMore};
    // bound the on-disk cache: keep the 12 most recently written lists
    while (lists.length > 12) {
      lists.remove(lists.keys.first);
    }
    p.setString(PrefsKeys.taskSnapshotCache, jsonEncode({'version': 1, 'lists': lists}));
  }
}
