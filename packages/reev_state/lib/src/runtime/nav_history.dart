/// Port of lib/taskNavigationHistory.ts (back/forward over tasks, automations,
/// plugin store). Immutable; max 50 entries; consecutive duplicates collapse.
const maxNavHistory = 50;

sealed class NavEntry {
  const NavEntry(this.workspacePath, this.workspaceIdentity);
  final String workspacePath;
  final String? workspaceIdentity;
  bool sameAs(NavEntry o);
}

class TaskNavEntry extends NavEntry {
  const TaskNavEntry(super.p, this.taskId, [super.i]);
  final String taskId;
  @override
  bool sameAs(NavEntry o) =>
      o is TaskNavEntry &&
      o.workspacePath == workspacePath &&
      o.workspaceIdentity == workspaceIdentity &&
      o.taskId == taskId;
}

class AutomationsNavEntry extends NavEntry {
  const AutomationsNavEntry(super.p, [super.i, this.automationId, this.tab]);
  final String? automationId;

  /// scheduled | idle | workflow
  final String? tab;
  @override
  bool sameAs(NavEntry o) =>
      o is AutomationsNavEntry &&
      o.workspacePath == workspacePath &&
      o.workspaceIdentity == workspaceIdentity &&
      o.automationId == automationId &&
      o.tab == tab;
}

class PluginStoreNavEntry extends NavEntry {
  const PluginStoreNavEntry(super.p, [super.i]);
  @override
  bool sameAs(NavEntry o) =>
      o is PluginStoreNavEntry &&
      o.workspacePath == workspacePath &&
      o.workspaceIdentity == workspaceIdentity;
}

class NavHistory {
  const NavHistory([this.entries = const [], this.cursor = -1]);
  final List<NavEntry> entries;
  final int cursor;

  NavEntry? get current => cursor >= 0 ? entries[cursor] : null;
  bool get canGoBack => cursor > 0;
  bool get canGoForward => cursor < entries.length - 1;

  NavHistory push(NavEntry e) {
    final cur = current;
    if (cur != null && cur.sameAs(e)) return this;
    var next = [...entries.sublist(0, cursor + 1), e];
    if (next.length > maxNavHistory) next = next.sublist(next.length - maxNavHistory);
    return NavHistory(next, next.length - 1);
  }

  (NavHistory, NavEntry)? back() =>
      canGoBack ? (NavHistory(entries, cursor - 1), entries[cursor - 1]) : null;
  (NavHistory, NavEntry)? forward() =>
      canGoForward ? (NavHistory(entries, cursor + 1), entries[cursor + 1]) : null;

  /// Drops a deleted task; the cursor stays on the current entry when it
  /// survives, otherwise on the nearest remaining position.
  NavHistory removeTask(String taskId) {
    final cur = current;
    final kept =
        entries.where((e) => !(e is TaskNavEntry && e.taskId == taskId)).toList();
    if (kept.length == entries.length) return this;
    if (kept.isEmpty) return const NavHistory();
    final idx = cur == null ? -1 : kept.indexWhere((e) => identical(e, cur));
    final c = idx >= 0 ? idx : (cursor < kept.length - 1 ? cursor : kept.length - 1);
    return NavHistory(kept, c < 0 ? 0 : c);
  }
}
