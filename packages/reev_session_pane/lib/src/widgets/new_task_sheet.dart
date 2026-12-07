import 'package:material_ui/material_ui.dart';
import '../l10n/strings.dart';

/// New task panel (reference: screen recording of the old app, t=169.5-175s,
/// 382x850 px measured on a 360pt screen, 1px = 0.94pt, +-1pt). Left-anchored
/// drawer, 75% of screen width (270pt of 360), full height, bg #0A0A0A, the
/// session dimmed behind the 90pt strip on the right. Content, top to bottom:
/// pill button "+ New task   Ctrl+N" (h30.2pt, #1C1C1C, r15.1pt, margin
/// 11.3pt); rows Plugin Marketplace / Automations (44.2pt pitch, icon 14.1pt,
/// label 13.2pt #D6D6D6); divider #1A1A1A; "TASK LIST" section header (9.4pt
/// ls1 #777) with trailing search / filter / close icons (14.1pt, 33.9pt
/// apart); collapsible "Projects v" and "Tasks v" groups (12.2pt #9A9A9A,
/// trailing + / circle-plus); project rows (32pt pitch, folder icon, name
/// 13.2pt #D6D6D6, trailing ... / list / add); empty state "No tasks yet"
/// (12.2pt #666, indented 42.4pt); task rows (30.2pt pitch, pin icon, title
/// 13.2pt, relative time 11.3pt #777, trash icon, selected row bg #1C1C1C
/// r11.3pt inset 8.5pt); bottom bar "Reev Agent" (avatar icon, 14.1pt w600,
/// trailing gear, 45.2pt tall, divider above).
/// Project/task names come from the caller (catalog-driven); the recording's
/// names appear only in test fixtures. Top-right corner radius is INFERRED
/// (panel top edge is under the status bar in every settled frame).
class NewTaskProjectEntry {
  const NewTaskProjectEntry(
      {required this.id, required this.name, this.taskCount = 0});
  final String id;
  final String name;
  final int taskCount;
}

class NewTaskItemEntry {
  const NewTaskItemEntry(
      {required this.id,
      required this.title,
      this.timeLabel = '',
      this.pinned = true,
      this.selected = false});
  final String id;
  final String title;
  final String timeLabel;
  final bool pinned;
  final bool selected;
}

class NewTaskSheet extends StatelessWidget {
  const NewTaskSheet({
    super.key,
    required this.projects,
    required this.tasks,
    this.projectsExpanded = true,
    this.tasksExpanded = true,
    this.onNewTask,
    this.onMarketplace,
    this.onAutomations,
    this.onSearch,
    this.onFilter,
    this.onClose,
    this.onToggleProjects,
    this.onToggleTasks,
    this.onAddProject,
    this.onProjectMenu,
    this.onProjectList,
    this.onProjectAddTask,
    this.onAddTask,
    this.onTaskTap,
    this.onTaskDelete,
    this.onAgentTap,
    this.onAgentSettings,
  });

  final List<NewTaskProjectEntry> projects;
  final List<NewTaskItemEntry> tasks;
  final bool projectsExpanded;
  final bool tasksExpanded;
  final VoidCallback? onNewTask;
  final VoidCallback? onMarketplace;
  final VoidCallback? onAutomations;
  final VoidCallback? onSearch;
  final VoidCallback? onFilter;
  final VoidCallback? onClose;
  final VoidCallback? onToggleProjects;
  final VoidCallback? onToggleTasks;
  final VoidCallback? onAddProject;
  final void Function(String projectId)? onProjectMenu;
  final void Function(String projectId)? onProjectList;
  final void Function(String projectId)? onProjectAddTask;
  final VoidCallback? onAddTask;
  final void Function(String taskId)? onTaskTap;
  final void Function(String taskId)? onTaskDelete;
  final VoidCallback? onAgentTap;
  final VoidCallback? onAgentSettings;

  static const double panelWidthFraction = 0.75;

  static const _panelBg = Color(0xFF0A0A0A);
  static const _card = Color(0xFF1C1C1C);
  static const _divider = Color(0xFF1A1A1A);
  static const _label = Color(0xFFD6D6D6);
  static const _group = Color(0xFF9A9A9A);
  static const _faint = Color(0xFF777777);
  static const _empty = Color(0xFF666666);

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final w = MediaQuery.sizeOf(context).width * panelWidthFraction;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    // The recording's one animated sheet: the drawer slides in from the
    // leading edge and settles within ~100ms (t=167.55-167.95 smear). Every
    // other sheet pops in fully formed inside one 50ms step, so they stay
    // instant.
    return TweenAnimationBuilder<Offset>(
      tween: Tween(begin: Offset(rtl ? 1 : -1, 0), end: Offset.zero),
      duration: const Duration(milliseconds: 100),
      curve: Curves.easeOut,
      builder: (context, slide, child) =>
          FractionalTranslation(translation: slide, child: child),
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: Container(
          key: const Key('new-task-sheet'),
          width: w,
          height: double.infinity,
          decoration: const BoxDecoration(
            color: _panelBg,
            borderRadius: BorderRadiusDirectional.only(
              topEnd: Radius.circular(15.1), // INFERRED: edge under status bar
              bottomEnd: Radius.circular(15.1),
            ),
          ),
          clipBehavior: Clip.antiAlias,
          child: Column(children: [
            Expanded(
              child: Builder(builder: (context) {
                final newTaskButton = Padding(
                  padding: const EdgeInsets.fromLTRB(11.3, 9.4, 11.3, 7.5),
                  child: InkWell(
                    key: const Key('new-task-button'),
                    onTap: onNewTask,
                    borderRadius: BorderRadius.circular(15.1),
                    child: Container(
                      height: 30.2,
                      decoration: BoxDecoration(
                          color: _card,
                          borderRadius: BorderRadius.circular(15.1)),
                      padding: const EdgeInsets.symmetric(horizontal: 11.3),
                      child: Row(children: [
                        const Icon(Icons.add, size: 14.1, color: _label),
                        const SizedBox(width: 7.5),
                        Text(s.t('newTask'),
                            style: const TextStyle(
                                fontSize: 13.2,
                                fontWeight: FontWeight.w600,
                                color: _label)),
                        const Spacer(),
                        Text(s.t('newTaskShortcut'),
                            style:
                                const TextStyle(fontSize: 10.4, color: _faint)),
                      ]),
                    ),
                  ),
                );
                final taskListHeader = Padding(
                  padding: const EdgeInsets.fromLTRB(11.3, 3.8, 11.3, 3.8),
                  child: Row(children: [
                    Text(s.t('taskListSection').toUpperCase(),
                        style: const TextStyle(
                            fontSize: 9.4, letterSpacing: 1.0, color: _faint)),
                    const Spacer(),
                    _IconBtn(
                        key: const Key('tasklist-search'),
                        icon: Icons.search,
                        onTap: onSearch),
                    const SizedBox(width: 18.9),
                    _IconBtn(
                        key: const Key('tasklist-filter'),
                        icon: Icons.filter_list_outlined,
                        onTap: onFilter),
                    const SizedBox(width: 18.9),
                    _IconBtn(
                        key: const Key('tasklist-close'),
                        icon: Icons.close,
                        onTap: onClose),
                  ]),
                );
                final projectsHeader = _GroupHeader(
                  key: const Key('projects-group'),
                  label: s.t('projectsSection'),
                  expanded: projectsExpanded,
                  onToggle: onToggleProjects,
                  trailing: _IconBtn(
                      key: const Key('projects-add'),
                      icon: Icons.add,
                      onTap: onAddProject),
                );
                final tasksHeader = _GroupHeader(
                  key: const Key('tasks-group'),
                  label: s.t('tasksSection'),
                  expanded: tasksExpanded,
                  onToggle: onToggleTasks,
                  trailing: _IconBtn(
                      key: const Key('tasks-add'),
                      icon: Icons.add_circle_outline,
                      onTap: onAddTask),
                );
                final noTasks = Padding(
                  padding: const EdgeInsetsDirectional.only(start: 42.4),
                  child: SizedBox(
                    height: 30.2,
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Text(s.t('noTasksYet'),
                          style:
                              const TextStyle(fontSize: 12.2, color: _empty)),
                    ),
                  ),
                );
                Widget projectRow(NewTaskProjectEntry p) => _ProjectRow(
                      key: Key('project-${p.id}'),
                      entry: p,
                      onMenu: () => onProjectMenu?.call(p.id),
                      onList: () => onProjectList?.call(p.id),
                      onAddTask: () => onProjectAddTask?.call(p.id),
                    );
                final projectRows = projectsExpanded
                    ? projects.fold<int>(
                        0, (a, p) => a + 1 + (p.taskCount == 0 ? 1 : 0))
                    : 0;
                final sheetItemCount =
                    6 + projectRows + 2 + (tasksExpanded ? tasks.length : 0);
                return ListView.builder(
                  padding: EdgeInsets.zero,
                  itemCount: sheetItemCount,
                  itemBuilder: (context, i) {
                    var j = i;
                    if (j == 0) return newTaskButton;
                    if (j == 1) {
                      return _NavRow(
                          key: const Key('new-task-marketplace'),
                          icon: Icons.grid_view_outlined,
                          label: s.t('pluginMarketplace'),
                          onTap: onMarketplace);
                    }
                    if (j == 2) {
                      return _NavRow(
                          key: const Key('new-task-automations'),
                          icon: Icons.smart_toy_outlined,
                          label: s.t('automations'),
                          onTap: onAutomations);
                    }
                    if (j == 3) {
                      return const Divider(
                          height: 15.1,
                          thickness: 1,
                          indent: 11.3,
                          endIndent: 11.3,
                          color: _divider);
                    }
                    if (j == 4) return taskListHeader;
                    if (j == 5) return projectsHeader;
                    j -= 6;
                    if (projectsExpanded) {
                      for (final p in projects) {
                        if (j == 0) return projectRow(p);
                        j--;
                        if (p.taskCount == 0) {
                          if (j == 0) return noTasks;
                          j--;
                        }
                      }
                    }
                    if (j == 0) return const SizedBox(height: 11.3);
                    if (j == 1) return tasksHeader;
                    j -= 2;
                    final t = tasks[j];
                    return Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8.5),
                      child: _TaskRow(
                        key: Key('task-${t.id}'),
                        entry: t,
                        onTap: () => onTaskTap?.call(t.id),
                        onDelete: () => onTaskDelete?.call(t.id),
                      ),
                    );
                  },
                );
              }),
            ),
            const Divider(height: 1, thickness: 1, color: _divider),
            SizedBox(
              height: 45.2,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 15.1),
                child: Row(children: [
                  InkWell(
                    key: const Key('agent-button'),
                    onTap: onAgentTap,
                    borderRadius: BorderRadius.circular(7.5),
                    child: Row(children: [
                      const Icon(Icons.person_outline,
                          size: 15.1, color: _label),
                      const SizedBox(width: 7.5),
                      Text(s.t('reevAgent'),
                          style: const TextStyle(
                              fontSize: 14.1,
                              fontWeight: FontWeight.w600,
                              color: _label)),
                    ]),
                  ),
                  const Spacer(),
                  _IconBtn(
                      key: const Key('agent-settings'),
                      icon: Icons.settings_outlined,
                      onTap: onAgentSettings),
                ]),
              ),
            ),
          ]),
        ),
      ),
    );
  }
}

class _IconBtn extends StatelessWidget {
  const _IconBtn({super.key, required this.icon, this.onTap});
  final IconData icon;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(7.5),
      child: Padding(
        padding: const EdgeInsets.all(1.9),
        child: Icon(icon, size: 14.1, color: NewTaskSheet._group),
      ),
    );
  }
}

class _NavRow extends StatelessWidget {
  const _NavRow(
      {super.key, required this.icon, required this.label, this.onTap});
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      child: SizedBox(
        height: 44.2,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 22.6),
          child: Row(children: [
            Icon(icon, size: 14.1, color: NewTaskSheet._group),
            const SizedBox(width: 15.1),
            Text(label,
                style: const TextStyle(
                    fontSize: 13.2, color: NewTaskSheet._label)),
          ]),
        ),
      ),
    );
  }
}

class _GroupHeader extends StatelessWidget {
  const _GroupHeader(
      {super.key,
      required this.label,
      required this.expanded,
      this.onToggle,
      this.trailing});
  final String label;
  final bool expanded;
  final VoidCallback? onToggle;
  final Widget? trailing;
  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 32,
      child: Padding(
        padding: const EdgeInsetsDirectional.only(start: 15.1, end: 11.3),
        child: Row(children: [
          // Ungated on purpose, and safe only while this sheet is unmounted in
          // the app: nothing supplies NewTaskSheet's two toggles from app/lib,
          // so mounting it there would leave these group headers looking
          // tappable and doing nothing. Gate this InkWell the day it is mounted.
          InkWell(
            onTap: onToggle,
            borderRadius: BorderRadius.circular(7.5),
            child: Row(children: [
              Text(label,
                  style: const TextStyle(
                      fontSize: 12.2, color: NewTaskSheet._group)),
              const SizedBox(width: 3.8),
              Icon(
                  expanded
                      ? Icons.keyboard_arrow_down
                      : Icons.keyboard_arrow_right,
                  size: 13.2,
                  color: NewTaskSheet._group),
            ]),
          ),
          const Spacer(),
          if (trailing != null) trailing!,
        ]),
      ),
    );
  }
}

class _ProjectRow extends StatelessWidget {
  const _ProjectRow(
      {super.key,
      required this.entry,
      this.onMenu,
      this.onList,
      this.onAddTask});
  final NewTaskProjectEntry entry;
  final VoidCallback? onMenu;
  final VoidCallback? onList;
  final VoidCallback? onAddTask;
  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 32,
      child: Padding(
        padding: const EdgeInsetsDirectional.only(start: 18.9, end: 11.3),
        child: Row(children: [
          const Icon(Icons.folder_outlined,
              size: 14.1, color: NewTaskSheet._group),
          const SizedBox(width: 9.4),
          Expanded(
            child: Text(entry.name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                    fontSize: 13.2, color: NewTaskSheet._label)),
          ),
          _IconBtn(
              key: Key('project-menu-${entry.id}'),
              icon: Icons.more_horiz,
              onTap: onMenu),
          const SizedBox(width: 11.3),
          _IconBtn(
              key: Key('project-list-${entry.id}'),
              icon: Icons.list,
              onTap: onList),
          const SizedBox(width: 11.3),
          _IconBtn(
              key: Key('project-add-${entry.id}'),
              icon: Icons.add_circle_outline,
              onTap: onAddTask),
        ]),
      ),
    );
  }
}

class _TaskRow extends StatelessWidget {
  const _TaskRow({super.key, required this.entry, this.onTap, this.onDelete});
  final NewTaskItemEntry entry;
  final VoidCallback? onTap;
  final VoidCallback? onDelete;
  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 1.9),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(11.3),
        child: Container(
          height: 30.2,
          decoration: BoxDecoration(
            color: entry.selected ? NewTaskSheet._card : null,
            borderRadius: BorderRadius.circular(11.3),
          ),
          padding: const EdgeInsets.symmetric(horizontal: 11.3),
          child: Row(children: [
            Icon(
                entry.pinned
                    ? Icons.push_pin_outlined
                    : Icons.chat_bubble_outline,
                size: 13.2,
                color: NewTaskSheet._group),
            const SizedBox(width: 9.4),
            Expanded(
              child: Text(entry.title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                      fontSize: 13.2, color: NewTaskSheet._label)),
            ),
            if (entry.timeLabel.isNotEmpty) ...[
              const SizedBox(width: 7.5),
              Text(entry.timeLabel,
                  style: const TextStyle(
                      fontSize: 11.3, color: NewTaskSheet._faint)),
            ],
            const SizedBox(width: 11.3),
            _IconBtn(
                key: Key('task-delete-${entry.id}'),
                icon: Icons.delete_outline,
                onTap: onDelete),
          ]),
        ),
      ),
    );
  }
}
