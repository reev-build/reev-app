import 'package:riverpod/riverpod.dart';

import '../prefs/prefs_keys.dart';
import '../prefs/prefs_repository.dart';

const settingsTabId = 'settings';

class WorkspaceTab {
  const WorkspaceTab({
    required this.id,
    required this.workspacePath,
    this.workspaceIdentity,
    this.availability = 'available',
    this.purpose,
  });
  final String id;
  final String workspacePath;
  final String? workspaceIdentity;

  /// available | unavailable-local-directory
  final String availability;
  final String? purpose;
  bool get isSettings => id == settingsTabId;

  Map<String, dynamic> toJson() => {
        'workspacePath': workspacePath,
        if (workspaceIdentity != null) 'workspaceIdentity': workspaceIdentity,
        if (availability != 'available') 'availability': availability,
        if (purpose != null) 'workspacePurpose': purpose,
      };
}

class TabsState {
  const TabsState({
    this.tabs = const [],
    this.activeTabId,
    this.expanded = const {},
    this.lastClosed,
  });
  final List<WorkspaceTab> tabs;
  final String? activeTabId;
  final Set<String> expanded;

  /// Last user-closed workspace (for undo / sidebar bookkeeping).
  final String? lastClosed;

  WorkspaceTab? get active =>
      tabs.where((t) => t.id == activeTabId).firstOrNull;
  String? get activeWorkspacePath => active?.isSettings == true ? null : active?.workspacePath;

  TabsState copyWith(
          {List<WorkspaceTab>? tabs,
          Object? activeTabId = _k,
          Set<String>? expanded,
          Object? lastClosed = _k}) =>
      TabsState(
          tabs: tabs ?? this.tabs,
          activeTabId: identical(activeTabId, _k) ? this.activeTabId : activeTabId as String?,
          expanded: expanded ?? this.expanded,
          lastClosed: identical(lastClosed, _k) ? this.lastClosed : lastClosed as String?);
}

const Object _k = Object();

/// Phone UI shows a workspace switcher; the model stays tab-shaped.
final tabsProvider = NotifierProvider<TabsNotifier, TabsState>(TabsNotifier.new);

class TabsNotifier extends Notifier<TabsState> {
  int _seq = 0;
  late PrefsRepository _prefs;

  @override
  TabsState build() {
    _prefs = ref.watch(prefsRepositoryProvider);
    return TabsState(expanded: _prefs.getStringSet(PrefsKeys.workspaceExpansion));
  }

  String _newId() => 'tab-${++_seq}';

  String addTab(String path, {String? identity, String availability = 'available', String? purpose}) {
    final t = WorkspaceTab(
        id: _newId(),
        workspacePath: path,
        workspaceIdentity: identity,
        availability: availability,
        purpose: purpose);
    state = state.copyWith(tabs: [...state.tabs, t], activeTabId: t.id);
    _persist();
    return t.id;
  }

  /// Reuses an existing tab for the same path+identity.
  String ensureWorkspaceTab(String path, {String? identity}) {
    final ex = state.tabs.where((t) =>
        !t.isSettings && t.workspacePath == path && t.workspaceIdentity == identity);
    if (ex.isNotEmpty) {
      state = state.copyWith(activeTabId: ex.first.id);
      return ex.first.id;
    }
    return addTab(path, identity: identity);
  }

  void closeTab(String id, {String origin = 'user-close'}) {
    final i = state.tabs.indexWhere((t) => t.id == id);
    if (i < 0) return;
    final closed = state.tabs[i];
    final rest = [...state.tabs]..removeAt(i);
    String? active = state.activeTabId;
    if (active == id) {
      active = rest.isEmpty ? null : rest[i.clamp(0, rest.length - 1)].id;
    }
    state = state.copyWith(
        tabs: rest,
        activeTabId: active,
        lastClosed: origin == 'user-close' && !closed.isSettings ? closed.workspacePath : state.lastClosed);
    _persist();
  }

  void activateTab(String id) {
    if (state.tabs.any((t) => t.id == id)) {
      state = state.copyWith(activeTabId: id);
      _persist();
    }
  }

  bool activateTabByPath(String path, {String? identity}) {
    final m = state.tabs.where((t) =>
        !t.isSettings && t.workspacePath == path && (identity == null || t.workspaceIdentity == identity));
    if (m.isEmpty) return false;
    state = state.copyWith(activeTabId: m.first.id);
    return true;
  }

  void openSettingsTab() {
    if (!state.tabs.any((t) => t.isSettings)) {
      state = state.copyWith(
          tabs: [...state.tabs, const WorkspaceTab(id: settingsTabId, workspacePath: '')]);
    }
    state = state.copyWith(activeTabId: settingsTabId);
  }

  /// Settings tab is pinned last; reordering only moves workspace tabs.
  void reorderWorkspaceTabs(int from, int to) {
    final ws = state.tabs.where((t) => !t.isSettings).toList();
    if (from < 0 || from >= ws.length) return;
    final item = ws.removeAt(from);
    ws.insert(to.clamp(0, ws.length), item);
    state = state.copyWith(tabs: [...ws, ...state.tabs.where((t) => t.isSettings)]);
    _persist();
  }

  void toggleExpanded(String path) {
    final s = {...state.expanded};
    if (!s.remove(path)) s.add(path);
    state = state.copyWith(expanded: s);
    _prefs.setStringSet(PrefsKeys.workspaceExpansion, s);
  }

  void expandAll(Iterable<String> paths) {
    state = state.copyWith(expanded: {...state.expanded, ...paths});
    _prefs.setStringSet(PrefsKeys.workspaceExpansion, state.expanded);
  }

  void collapseAll(Iterable<String> paths) {
    state = state.copyWith(expanded: state.expanded.difference(paths.toSet()));
    _prefs.setStringSet(PrefsKeys.workspaceExpansion, state.expanded);
  }

  // ---- persistence: never trust persisted layout (sanitize on load) ----

  void _persist() => _prefs.setJson(PrefsKeys.tabsRestore, {
        'version': 1,
        'activeIndex': state.tabs.where((t) => !t.isSettings).toList().indexWhere((t) => t.id == state.activeTabId),
        'tabs': state.tabs.where((t) => !t.isSettings).map((t) => t.toJson()).toList(),
      });

  /// Restores tabs; entries that are malformed, empty or duplicated are
  /// dropped. [pathExists] lets the host mark vanished directories.
  void restore({bool Function(String path)? pathExists}) {
    final m = _prefs.getJsonMap(PrefsKeys.tabsRestore);
    if (m == null || m['version'] != 1) return;
    final raw = (m['tabs'] as List?) ?? const [];
    final seen = <String>{};
    final tabs = <WorkspaceTab>[];
    for (final e in raw) {
      final p = e is String ? e : (e is Map ? e['workspacePath'] : null);
      if (p is! String || p.isEmpty) continue;
      final ident = e is Map ? e['workspaceIdentity'] as String? : null;
      if (!seen.add('$p|$ident')) continue;
      final gone = pathExists != null && !pathExists(p);
      tabs.add(WorkspaceTab(
          id: _newId(),
          workspacePath: p,
          workspaceIdentity: ident,
          availability: gone ? 'unavailable-local-directory' : 'available'));
    }
    final ai = m['activeIndex'];
    state = state.copyWith(
        tabs: tabs,
        activeTabId: tabs.isEmpty ? null : tabs[(ai is int && ai >= 0 && ai < tabs.length) ? ai : 0].id);
  }
}
