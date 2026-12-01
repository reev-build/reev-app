import 'package:riverpod/riverpod.dart';

import '../core/workspace_key.dart';

/// Repository for one server-owned resource kind (hooks, skills, ...).
/// Rust owns the data; Flutter only caches the last fetched list.
abstract class ResourceRepository<T> {
  Future<List<T>> list(WorkspaceKey key, String scope);
  Future<void> setEnabled(WorkspaceKey key, String scope, String id, bool enabled) =>
      throw UnsupportedError('setEnabled');
  Future<T> create(WorkspaceKey key, String scope, Map<String, dynamic> input) =>
      throw UnsupportedError('create');
  Future<T> update(WorkspaceKey key, String scope, String id, Map<String, dynamic> patch) =>
      throw UnsupportedError('update');
  Future<void> delete(WorkspaceKey key, String scope, String id) =>
      throw UnsupportedError('delete');
}

/// Family arg: workspace + scope (provider name, "project"/"user", ...).
class ResourceArg {
  const ResourceArg(this.workspace, [this.scope = '']);
  final WorkspaceKey workspace;
  final String scope;
  @override
  bool operator ==(Object o) => o is ResourceArg && o.workspace == workspace && o.scope == scope;
  @override
  int get hashCode => Object.hash(workspace, scope);
}

class ResourceState<T> {
  ResourceState({List<T>? items, this.loading = false, this.error, this.operatingId})
      : items = items ?? <T>[]; // not const: const [] would be List<Never>
  final List<T> items;
  final bool loading;
  final String? error;

  /// Id of the item with a mutation in flight (disables its row).
  final String? operatingId;

  ResourceState<T> copyWith({List<T>? items, bool? loading, Object? error = _k, Object? operatingId = _k}) =>
      ResourceState<T>(
          items: items ?? this.items,
          loading: loading ?? this.loading,
          error: identical(error, _k) ? this.error : error as String?,
          operatingId: identical(operatingId, _k) ? this.operatingId : operatingId as String?);
}

const Object _k = Object();

/// ONE pattern for the ~12 workspace resource stores. The family argument
/// carries the workspace key, so a workspace switch creates a new instance:
/// the old `loadedWorkspaceKey` guards are gone. A late response after
/// dispose/refresh is dropped by the request-generation check.
class WorkspaceResourceNotifier<T> extends FamilyNotifier<ResourceState<T>, ResourceArg> {
  WorkspaceResourceNotifier(this._repo, this._idOf);
  final ProviderListenable<ResourceRepository<T>> _repo;
  final String Function(T) _idOf;
  int _gen = 0;
  bool _disposed = false;

  ResourceRepository<T> get _r => ref.read(_repo);

  @override
  ResourceState<T> build(ResourceArg arg) {
    _disposed = false;
    ref.onDispose(() => _disposed = true);
    Future.microtask(refresh);
    return ResourceState<T>();
  }

  Future<void> refresh() async {
    final g = ++_gen;
    state = state.copyWith(loading: true, error: null);
    try {
      final items = await _r.list(arg.workspace, arg.scope);
      if (_disposed || g != _gen) return; // stale response
      state = state.copyWith(items: items, loading: false);
    } catch (e) {
      if (_disposed || g != _gen) return;
      state = state.copyWith(loading: false, error: e.toString());
    }
  }

  Future<void> _op(String? id, Future<void> Function() f) async {
    state = state.copyWith(operatingId: id, error: null);
    try {
      await f();
      if (_disposed) return;
      await refresh();
    } catch (e) {
      if (_disposed) return;
      state = state.copyWith(error: e.toString());
      rethrow;
    } finally {
      if (!_disposed) state = state.copyWith(operatingId: null);
    }
  }

  Future<void> setEnabled(String id, bool enabled) =>
      _op(id, () => _r.setEnabled(arg.workspace, arg.scope, id, enabled));
  Future<void> create(Map<String, dynamic> input) =>
      _op(null, () => _r.create(arg.workspace, arg.scope, input));
  Future<void> update(String id, Map<String, dynamic> patch) =>
      _op(id, () => _r.update(arg.workspace, arg.scope, id, patch));
  Future<void> remove(String id) => _op(id, () => _r.delete(arg.workspace, arg.scope, id));
  T? byId(String id) => state.items.where((x) => _idOf(x) == id).firstOrNull;
}

typedef Json = Map<String, dynamic>;

/// Declares a resource provider family from a repository provider + id key.
NotifierProviderFamily<WorkspaceResourceNotifier<Json>, ResourceState<Json>, ResourceArg>
    resourceProvider(Provider<ResourceRepository<Json>> repo, String idKey) =>
        NotifierProvider.family<WorkspaceResourceNotifier<Json>, ResourceState<Json>, ResourceArg>(
            (() => WorkspaceResourceNotifier<Json>(repo, (x) => x[idKey].toString())));

Provider<ResourceRepository<Json>> _unset(String n) =>
    Provider<ResourceRepository<Json>>((ref) => throw UnimplementedError('override $n'));

// Repositories (override with Rust-backed implementations).
final mcpRepositoryProvider = _unset('mcpRepositoryProvider');
final pluginsRepositoryProvider = _unset('pluginsRepositoryProvider');
final hooksRepositoryProvider = _unset('hooksRepositoryProvider');
final skillsRepositoryProvider = _unset('skillsRepositoryProvider');
final commandsRepositoryProvider = _unset('commandsRepositoryProvider');
final subagentsRepositoryProvider = _unset('subagentsRepositoryProvider');
final automationsRepositoryProvider = _unset('automationsRepositoryProvider');
final offPeakRepositoryProvider = _unset('offPeakRepositoryProvider');
final savedWorkflowsRepositoryProvider = _unset('savedWorkflowsRepositoryProvider');

// Resource providers (replace McpStore, PluginManagementStore+PluginStore, HooksStore,
// SkillStore, CommandsStore, SubagentsStore+SubagentsContextStore,
// AutomationManagementStore, OffPeakTaskStore, SavedWorkflowStore).
final mcpServersProvider = resourceProvider(mcpRepositoryProvider, 'id');
final pluginsProvider = resourceProvider(pluginsRepositoryProvider, 'id');
final hooksProvider = resourceProvider(hooksRepositoryProvider, 'id');
final skillsProvider = resourceProvider(skillsRepositoryProvider, 'id');
final commandsProvider = resourceProvider(commandsRepositoryProvider, 'name');
final subagentsProvider = resourceProvider(subagentsRepositoryProvider, 'id');
final automationsProvider = resourceProvider(automationsRepositoryProvider, 'id');
final offPeakTasksProvider = resourceProvider(offPeakRepositoryProvider, 'id');
final savedWorkflowsProvider = resourceProvider(savedWorkflowsRepositoryProvider, 'id');

/// MCP: the six per-provider add/update/delete triples collapse into this.
enum McpSource { zcodeAgent, claudeCli, geminiCli, codexCli, openCode, generic }

extension McpAdd on WorkspaceResourceNotifier<Json> {
  Future<void> addServer(McpSource source, Json server) =>
      create({...server, 'source': source.name});
}
