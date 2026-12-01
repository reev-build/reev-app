import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// One row of the task list.
class SidebarTask {
  const SidebarTask(
      {required this.id, required this.title, this.running = false, this.unread = false, this.error = false});
  final String id;
  final String title;
  final bool running;
  final bool unread;
  final bool error;
}

/// A project node with its tasks (original "by project" view).
class SidebarProject {
  const SidebarProject({required this.id, required this.name, required this.tasks, this.pinned = false});
  final String id;
  final String name;
  final List<SidebarTask> tasks;
  final bool pinned;
}

/// Original MobileProjectSidebar composition, top to bottom:
/// navigation (px12, pt8+safe, pb8): New task button (bordered, secondary
/// fill, 12px radius, primary plus badge), then plain Plugins and Automations
/// rows; a header band between 1px border/50 lines ("TASK LIST" caps label,
/// search / view / close icon buttons, 12px radius); the scrolling task list;
/// footer (px8, pt8, pb8+safe) with account label and settings.
/// Shapes follow the original per element: 12px-radius cards for tasks,
/// plain rows for nav, round dots for status. No pills.
/// Lucide approximations: Blocks to extension_outlined, CalendarClock to
/// schedule, Plus to add, ListFilter to filter_list, Folder to folder_outlined.
class ReevSidebar extends StatelessWidget {
  const ReevSidebar({
    super.key,
    required this.tasks,
    this.projects = const [],
    this.selectedId,
    required this.onNewTask,
    required this.onAutomations,
    required this.onMarketplace,
    required this.onOpenTask,
    required this.onSettings,
    this.onSearch,
    this.onViewMenu,
    this.onClose,
    this.onNewTaskInProject,
    this.accountLabel,
    this.loading = false,
  });
  final List<SidebarTask> tasks;
  final List<SidebarProject> projects;
  final String? selectedId;
  final VoidCallback onNewTask;
  final VoidCallback onAutomations;
  final VoidCallback onMarketplace;
  final void Function(String id) onOpenTask;
  final VoidCallback onSettings;
  final VoidCallback? onSearch;
  final VoidCallback? onViewMenu;
  final VoidCallback? onClose;
  final void Function(String projectId)? onNewTaskInProject;
  final String? accountLabel;
  final bool loading;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final safe = MediaQuery.viewPaddingOf(context);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: ColoredBox(
        color: colors.sidebar,
        child: Column(children: [
          Padding(
            padding: EdgeInsetsDirectional.fromSTEB(12, 8 + safe.top, 12, 8),
            child: Column(children: [
              _NewTaskButton(label: r.sidebarNewTask, onTap: onNewTask),
              const SizedBox(height: 6),
              _NavRow(
                  key: const ValueKey('sb.marketplace'),
                  icon: Icons.extension_outlined,
                  label: r.workspaceOpenPluginsSettings,
                  onTap: onMarketplace),
              const SizedBox(height: 6),
              _NavRow(
                  key: const ValueKey('sb.automations'),
                  icon: Icons.schedule,
                  label: r.workspaceOpenScheduledSettings,
                  onTap: onAutomations),
            ]),
          ),
          DecoratedBox(
            decoration: BoxDecoration(
              border: Border.symmetric(
                  horizontal: BorderSide(color: colors.border.withValues(alpha: 0.5))),
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(8, 4, 8, 4),
              child: Row(children: [
                Expanded(
                  child: Padding(
                    padding: const EdgeInsetsDirectional.only(start: 4),
                    child: Semantics(
                      container: true,
                      header: true,
                      child: Text(
                        r.taskListTitle.toUpperCase(),
                        style: context.typography.xs.copyWith(
                          color: colors.foregroundSubtle,
                          fontWeight: FontWeight.w500,
                          letterSpacing: 1.4,
                        ),
                      ),
                    ),
                  ),
                ),
                if (onSearch != null)
                  _IconTap(
                      key: const ValueKey('sb.search'),
                      label: r.commandCenterOpen,
                      icon: Icons.search,
                      onTap: onSearch!),
                if (onViewMenu != null)
                  _IconTap(
                      key: const ValueKey('sb.view'),
                      label: r.projectView,
                      icon: Icons.filter_list,
                      onTap: onViewMenu!),
                if (onClose != null)
                  _IconTap(
                      key: const ValueKey('sb.close'),
                      label: r.commonClose,
                      icon: Icons.close,
                      onTap: onClose!),
              ]),
            ),
          ),
          Expanded(
            child: ListView(
              padding: const EdgeInsetsDirectional.fromSTEB(8, 8, 8, 8),
              children: [
                if (loading)
                  Semantics(
                    liveRegion: true,
                    label: r.taskListTitle,
                    child: const SizedBox(height: 40),
                  )
                else if (projects.isNotEmpty)
                  for (final p in projects)
                    _ProjectNode(
                      project: p,
                      selectedId: selectedId,
                      onOpenTask: onOpenTask,
                      onNewTask: onNewTaskInProject,
                      untitled: r.taskListUntitled,
                      newTaskLabel: r.sidebarNewTask,
                    )
                else
                  for (final t in tasks)
                    _TaskCard(
                      key: ValueKey('sb.task.${t.id}'),
                      task: t,
                      title: t.title.isEmpty ? r.taskListUntitled : t.title,
                      selected: t.id == selectedId,
                      onTap: () => onOpenTask(t.id),
                    ),
              ],
            ),
          ),
          Padding(
            padding: EdgeInsetsDirectional.fromSTEB(8, 8, 8, 8 + safe.bottom),
            child: Row(children: [
              Expanded(
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(start: 4),
                  child: Text(
                    accountLabel ?? '',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.sm.copyWith(color: colors.foregroundSubtle),
                  ),
                ),
              ),
              _IconTap(
                  key: const ValueKey('sb.settings'),
                  label: r.settingsTitle,
                  icon: Icons.settings_outlined,
                  onTap: onSettings),
            ]),
          ),
        ]),
      ),
    );
  }
}

/// Bordered secondary button with the primary plus badge (original
/// MobileProjectSidebarActions). 48dp hit area, 40px card.
class _NewTaskButton extends StatelessWidget {
  const _NewTaskButton({required this.label, required this.onTap});
  final String label;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      container: true,
      button: true,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        key: const ValueKey('sb.newTask'),
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Center(
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: c.secondary,
                borderRadius: BorderRadius.circular(12),
                border: Border.all(color: c.border.withValues(alpha: 0.7)),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 40),
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  child: Row(children: [
                    DecoratedBox(
                      decoration: BoxDecoration(
                          color: c.primary, borderRadius: BorderRadius.circular(8)),
                      child: SizedBox(
                          width: 24,
                          height: 24,
                          child: Icon(Icons.add, size: 14, color: c.primaryForeground)),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(label,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: context.typography.sm
                              .copyWith(color: c.foreground, fontWeight: FontWeight.w500)),
                    ),
                  ]),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Plain nav row: 16px icon, medium label, no fill, 48dp hit.
class _NavRow extends StatelessWidget {
  const _NavRow({super.key, required this.icon, required this.label, required this.onTap});
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      container: true,
      button: true,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: Row(children: [
              Icon(icon, size: 16, color: c.foregroundSubtle),
              const SizedBox(width: 8),
              Expanded(
                child: Text(label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.sm
                        .copyWith(color: c.foregroundSubtle, fontWeight: FontWeight.w500)),
              ),
            ]),
          ),
        ),
      ),
    );
  }
}

/// Original task row: 12px-radius card, border/25, card/40 fill, selected
/// fill with border; 16px status slot (unread blue dot, error dot, spinner),
/// title fades at the end instead of an ellipsis.
class _TaskCard extends StatelessWidget {
  const _TaskCard({super.key, required this.task, required this.title, required this.selected, required this.onTap});
  final SidebarTask task;
  final String title;
  final bool selected;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    Widget status() {
      if (task.error) {
        return Container(
            width: 6, height: 6, decoration: BoxDecoration(color: c.destructive, shape: BoxShape.circle));
      }
      if (task.running) {
        return SizedBox(
            width: 14,
            height: 14,
            child: CircularProgressIndicator(strokeWidth: 1.6, color: c.foregroundSubtle));
      }
      if (task.unread) {
        return Container(
            width: 7, height: 7, decoration: BoxDecoration(color: c.iconBlue, shape: BoxShape.circle));
      }
      return const SizedBox.shrink();
    }

    return Semantics(
      container: true,
      button: true,
      selected: selected,
      label: title,
      excludeSemantics: true,
      child: GestureDetector(
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: selected ? c.selected : c.card.withValues(alpha: 0.4),
                borderRadius: BorderRadius.circular(12),
                border: Border.all(
                    color: selected ? c.border : c.border.withValues(alpha: 0.25)),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 40),
                child: Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(10, 6, 8, 6),
                  child: Row(children: [
                    SizedBox(width: 16, height: 16, child: Center(child: status())),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(title,
                          maxLines: 1,
                          softWrap: false,
                          overflow: TextOverflow.fade,
                          style: context.typography.base.copyWith(color: c.foreground)),
                    ),
                  ]),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Project node: 48dp row (original max-md h-11), folder icon, subtle name,
/// add-task icon; tasks indented below when expanded.
class _ProjectNode extends StatefulWidget {
  const _ProjectNode({
    required this.project,
    required this.selectedId,
    required this.onOpenTask,
    required this.onNewTask,
    required this.untitled,
    required this.newTaskLabel,
  });
  final SidebarProject project;
  final String? selectedId;
  final void Function(String) onOpenTask;
  final void Function(String)? onNewTask;
  final String untitled;
  final String newTaskLabel;
  @override
  State<_ProjectNode> createState() => _ProjectNodeState();
}

class _ProjectNodeState extends State<_ProjectNode> {
  bool _open = true;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final p = widget.project;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      SizedBox(
        height: 48,
        child: Row(children: [
          Expanded(
            child: Semantics(
              container: true,
              button: true,
              expanded: _open,
              label: p.name,
              excludeSemantics: true,
              child: GestureDetector(
                key: ValueKey('sb.project.${p.id}'),
                onTap: () => setState(() => _open = !_open),
                behavior: HitTestBehavior.opaque,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(start: 12),
                  child: Row(children: [
                    Icon(_open ? Icons.folder_open_outlined : Icons.folder_outlined,
                        size: 16, color: c.foregroundSubtle),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(p.name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: context.typography.base.copyWith(color: c.foregroundSubtle)),
                    ),
                  ]),
                ),
              ),
            ),
          ),
          if (widget.onNewTask != null)
            _IconTap(
                key: ValueKey('sb.project.${p.id}.new'),
                label: widget.newTaskLabel,
                icon: Icons.add_comment_outlined,
                onTap: () => widget.onNewTask!(p.id)),
        ]),
      ),
      if (_open)
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 8, top: 2),
          child: Column(children: [
            for (final t in p.tasks)
              _TaskCard(
                key: ValueKey('sb.task.${t.id}'),
                task: t,
                title: t.title.isEmpty ? widget.untitled : t.title,
                selected: t.id == widget.selectedId,
                onTap: () => widget.onOpenTask(t.id),
              ),
          ]),
        ),
    ]);
  }
}

/// 48dp hit area, 36px visual, 12px radius feedback shape.
class _IconTap extends StatelessWidget {
  const _IconTap({super.key, required this.label, required this.icon, required this.onTap});
  final String label;
  final IconData icon;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) => Semantics(
        container: true,
        button: true,
        label: label,
        excludeSemantics: true,
        child: GestureDetector(
          onTap: onTap,
          behavior: HitTestBehavior.opaque,
          child: SizedBox(
            width: 48,
            height: 48,
            child: Icon(icon, size: 20, color: context.colors.foregroundSubtle),
          ),
        ),
      );
}
