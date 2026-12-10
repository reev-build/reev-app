import 'dart:convert';

import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// Session titles arrive from the hub verbatim (derived engine-side from the
/// first user text). When that text was raw JSON (a pasted tool call), the
/// sidebar would show the blob; collapse it to empty so callers render the
/// existing taskListUntitled label instead. Truncated or non-JSON text is
/// kept as-is.
String sanitizeSessionTitle(String raw) {
  final t = raw.trim();
  if (t.startsWith('{') || t.startsWith('[')) {
    try {
      jsonDecode(t);
      return '';
    } on FormatException {
      // Not complete JSON: keep the text as-is.
    }
  }
  return raw;
}


/// One row of the task list.
class SidebarTask {
  const SidebarTask(
      {required this.id,
      required this.title,
      this.running = false,
      this.unread = false,
      this.error = false,
      this.waiting = false,
      this.interactionKind = ReevInteractionKind.permission,
      this.interactionId,
      this.interactionToolName,
      this.autoResolutionState,
      this.countdownVisibleAtMs,
      this.countdownDeadlineAtMs,
      this.snoozeLabel,
      this.onSnoozeCountdown,
      this.sessionFilePath,
      this.eventLogPath,
      this.time,
      this.statusColor,
      this.pinned = false,
      this.archived = false,
      this.added = 0,
      this.removed = 0,
      this.remoteUnavailable = false,
      this.createdAtMs,
      this.updatedAtMs});
  final bool pinned, archived;
  final String id;
  /// Lines added/removed by the task's turns (reference TaskListItem.tsx:433-438:
  /// `+N` in diff-added, `-N` in diff-removed). Zero on both = no summary.
  final int added, removed;

  /// The row's workspace is remote and its connection is not up (reference
  /// TaskListItem.tsx:89-97: remote identity plus a disconnected/reconnecting
  /// overlay). The hub reports only "online" today, so this stays false until
  /// it reports anything else.
  final bool remoteUnavailable;
  final String title;
  final bool running;
  final bool unread;
  final bool error;

  /// The session is blocked on the user's Allow/Deny answer: the engine reports
  /// `waiting_permission` and flips it back when the answer lands
  /// (backend/crates/reev-agent-core/src/wire.rs:900-906), so this flag is the
  /// wire status and nothing else. No client-side timeout, no latch: an
  /// approval that is answered stops showing it on the next state.updated.
  final bool waiting;

  /// Which prompt the session is blocked on (reference TaskInteractionBadge
  /// .tsx:16: permission | userInput). A model question reaches the row through
  /// the hub's pendingInteraction head, not through the status string, so it
  /// carries its own kind here.
  final ReevInteractionKind interactionKind;

  /// The prompt's auto-resolution window, epoch millis, when it will answer
  /// itself. Both null = no countdown.
  final int? countdownVisibleAtMs, countdownDeadlineAtMs;

  /// The prompt's id, its toolName and its autoResolution state, as the hub's
  /// index summary reports them. Together they decide whether the badge's tap
  /// exists: only an AskUserQuestion counts down, and a snoozed one cannot be
  /// snoozed again (reevInteractionBadgePresentation).
  final String? interactionId, interactionToolName, autoResolutionState;

  /// The catalog's words for the tap (`taskList.stopCountdown`).
  final String? snoozeLabel;

  /// Stops this prompt's countdown. Null when the row has no transport, which
  /// also leaves the glyph a plain mark.
  final Future<bool> Function(String interactionId)? onSnoozeCountdown;

  /// The session's transcript and event-log files, as the host derives them
  /// (backend/crates/reev-index/src/types.rs:154-166). Null when the summary
  /// carried none; the menu then omits the copy entry rather than copying ''.
  final String? sessionFilePath, eventLogPath;

  /// Preformatted relative-time label (original formatTaskRelativeTime).
  final String? time;

  /// Status dot color (brand while running, destructive on error).
  final Color? statusColor;

  /// Raw timestamps for the ordering model (reference ZCodeTaskMeta.createdAt /
  /// updatedAt). [time] is the drawn label; these are what a sort reads. Null
  /// when the index did not report one - an absent timestamp is not a zero.
  final int? createdAtMs, updatedAtMs;
}

/// The period a session's last activity falls in, in local time with Monday as
/// the first day of the week. The reference's own grouping (taskTimeline.today
/// .. older) and the reason these are the labels the list passes in.
enum SidebarPeriod {
  today,
  yesterday,
  thisWeek,
  lastWeek,
  thisMonth,
  lastMonth,
  older,
}

DateTime _dayOf(DateTime t) => DateTime(t.year, t.month, t.day);

/// Which period [ms] (epoch millis) belongs to, read against [now]. A timestamp
/// in the future reads as today: a clock that disagrees with the index is not a
/// reason to hide a row.
SidebarPeriod sidebarPeriodOf(int ms, DateTime now) {
  final at = _dayOf(DateTime.fromMillisecondsSinceEpoch(ms));
  final today = _dayOf(now);
  final days = today.difference(at).inDays;
  if (days <= 0) return SidebarPeriod.today;
  if (days == 1) return SidebarPeriod.yesterday;
  final weekStart = today.subtract(Duration(days: today.weekday - 1));
  if (!at.isBefore(weekStart)) return SidebarPeriod.thisWeek;
  final lastWeekStart = weekStart.subtract(const Duration(days: 7));
  if (!at.isBefore(lastWeekStart)) return SidebarPeriod.lastWeek;
  if (at.year == today.year && at.month == today.month) {
    return SidebarPeriod.thisMonth;
  }
  final lastMonth = DateTime(today.year, today.month - 1, 1);
  if (at.year == lastMonth.year && at.month == lastMonth.month) {
    return SidebarPeriod.lastMonth;
  }
  return SidebarPeriod.older;
}

/// The words the sections are drawn with, passed in by the call site from the
/// catalog so the list never keeps its own copy of them.
class SidebarSectionLabels {
  const SidebarSectionLabels({required this.pinned, required this.periods});
  final String pinned;
  final Map<SidebarPeriod, String> periods;
}

/// One labelled stretch of the recently-updated list. A null [label] means the
/// rows carry no timestamp at all: they are still listed, at the end, with no
/// period claimed for them, because inventing one would be a date nobody
/// reported.
class SidebarSection {
  const SidebarSection(this.label, this.tasks);
  final String? label;
  final List<SidebarTask> tasks;
}

/// The recently-updated list, sectioned: pinned sessions first under their own
/// label, then the rest by the period of their last activity, in the reference's
/// order. Order inside a section is the order it arrived in, which is the sort
/// the user chose; this never re-sorts, and a pinned session appears once, in
/// the pinned section, never again in its period.
List<SidebarSection> sidebarSections(
    List<SidebarTask> tasks, DateTime now, SidebarSectionLabels labels) {
  final pinned = [for (final t in tasks) if (t.pinned) t];
  final buckets = <SidebarPeriod, List<SidebarTask>>{};
  final undated = <SidebarTask>[];
  for (final t in tasks) {
    if (t.pinned) continue;
    final ms = t.updatedAtMs ?? t.createdAtMs;
    if (ms == null) {
      undated.add(t);
      continue;
    }
    buckets.putIfAbsent(sidebarPeriodOf(ms, now), () => []).add(t);
  }
  return [
    if (pinned.isNotEmpty) SidebarSection(labels.pinned, pinned),
    for (final p in SidebarPeriod.values)
      if ((buckets[p] ?? const <SidebarTask>[]).isNotEmpty)
        SidebarSection(labels.periods[p], buckets[p]!),
    if (undated.isNotEmpty) SidebarSection(null, undated),
  ];
}

/// A project node with its tasks (original "by project" view).
class SidebarProject {
  const SidebarProject(
      {required this.id,
      required this.name,
      required this.tasks,
      this.pinned = false,
      this.hostTag});
  final String id;
  final String name;
  final List<SidebarTask> tasks;
  final bool pinned;

  /// Host label chip on workspace groups (original "work-mac" tag).
  final String? hostTag;
}

/// SidebarTask -> design-package row data for the grouped list.
ReevSidebarTaskData _groupTask(SidebarTask t, String waitingLabel) => ReevSidebarTaskData(
      id: t.id,
      title: t.title,
      time: t.time,
      status: t.statusColor,
      unread: t.unread,
      waiting: t.waiting,
      waitingLabel: waitingLabel,
      interactionKind: t.interactionKind,
      interactionId: t.interactionId,
      interactionToolName: t.interactionToolName,
      hasAutoResolution: t.autoResolutionState != null,
      autoResolutionState: t.autoResolutionState,
      countdownVisibleAtMs: t.countdownVisibleAtMs,
      countdownDeadlineAtMs: t.countdownDeadlineAtMs,
      snoozeLabel: t.snoozeLabel,
      onSnoozeCountdown: t.onSnoozeCountdown,
    );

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
    this.onArchives,
    this.onViewMenu,
    this.onClose,
    this.onNewTaskInProject,
    this.onTaskAction,
    this.accountLabel,
    this.loading = false,
    this.indexError = false,
    this.onRetry,
    this.onReorderTask,
    this.reorderHandleLabel = '',
    this.now,
  });
  final List<SidebarTask> tasks;
  final List<SidebarProject> projects;
  final String? selectedId;
  final VoidCallback onNewTask;
  final VoidCallback onAutomations;
  final VoidCallback onMarketplace;

  /// Opens the archived sessions list (Settings > Archives).
  final VoidCallback? onArchives;
  final void Function(String id) onOpenTask;
  final VoidCallback onSettings;
  final VoidCallback? onSearch;
  final VoidCallback? onViewMenu;
  final VoidCallback? onClose;
  final void Function(String projectId)? onNewTaskInProject;

  /// Long-press context menu on a task row (original mobile affordance).
  final void Function(String taskId)? onTaskAction;

  /// Manual reordering: (group, the group's drawn unpinned ids, moved, target).
  /// Null means rows do not drag - the list only carries a drag handle while a
  /// manual order is the one on screen.
  final void Function(String groupId, List<String> drawn, String moved,
      String target)? onReorderTask;

  /// Accessible name for a row's drag handle.
  final String reorderHandleLabel;

  /// The clock the list's date sections are read against. Null uses the system
  /// clock; tests pass a fixed one so a bucket boundary is a fact and not the
  /// hour the suite happened to run at.
  final DateTime? now;
  final String? accountLabel;
  final bool loading;

  /// The sessions index failed to load, so the list below is empty because
  /// nothing arrived, not because there is nothing. An empty list with no
  /// message reads as "you have no tasks", which is a lie.
  final bool indexError;
  final VoidCallback? onRetry;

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
              if (onArchives != null) ...[
                const SizedBox(height: 6),
                _NavRow(
                    key: const ValueKey('sb.archives'),
                    icon: Icons.archive_outlined,
                    label: r.archivesTitle,
                    onTap: onArchives!),
              ],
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
                    // Grouped view: the list renders its own PROJECTS / CHATS
                    // section labels, so the band title drops out (original).
                    child: projects.isEmpty
                        ? Semantics(
                            container: true,
                            header: true,
                            child: Text(
                              r.taskListTitle.toUpperCase(),
                              style: context.typography.xs.copyWith(
                                color: colors.foregroundSubtle,
                                fontWeight: FontWeight.w500,
                                letterSpacing: hasCursiveLetters(r.taskListTitle) ? 0 : 1.4,
                              ),
                            ),
                          )
                        : const SizedBox.shrink(),
                  ),
                ),
                if (onSearch != null)
                  _IconTap(
                      key: const ValueKey('sb.search'),
                      pressScale: true,
                      label: r.commandCenterOpen,
                      icon: Icons.search,
                      onTap: onSearch!),
                if (onViewMenu != null)
                  _IconTap(
                      key: const ValueKey('sb.view'),
                      pressScale: true,
                      label: r.projectView,
                      icon: Icons.filter_list,
                      onTap: onViewMenu!),
                if (onClose != null)
                  _IconTap(
                      key: const ValueKey('sb.close'),
                      pressScale: true,
                      label: r.commonClose,
                      icon: Icons.close,
                      onTap: onClose!),
              ]),
            ),
          ),
          // Reference project-sidebar/index.tsx:419-423 renders a failed index
          // as a role="alert" line in the list area and keeps the rows that
          // already loaded. Ours used to swap the whole list area for that
          // text, so a refresh failure either hid the sessions or said nothing
          // at all when there were rows. The line lives here, under the header
          // band, so it is visible without scrolling; the reference puts the
          // same line after the rows.
          if (indexError)
            _IndexErrorNotice(
              message: r.taskListRemoteConnectionUnknown,
              retry: r.commonRetry,
              onRetry: onRetry,
            ),
          Expanded(
            child: loading
                ? ListView(
                    padding: const EdgeInsetsDirectional.fromSTEB(8, 8, 8, 8),
                    children: [
                      // The first load is not a silent gap: the reference
                      // draws a spinner and "Loading tasks..."
                      // (TaskListLoadingHint.tsx:8-11, used at TaskList.tsx:452),
                      // so the list says it is working instead of showing 40dp
                      // of nothing (report row 133).
                      Semantics(
                        liveRegion: true,
                        child: Padding(
                          padding: const EdgeInsetsDirectional.fromSTEB(
                              10, 4, 10, 4),
                          child: Row(children: [
                            SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                  color: colors.foregroundSubtle),
                            ),
                            const SizedBox(width: 8),
                            Flexible(
                              child: Text(
                                r.taskListLoading,
                                style: context.typography.base
                                    .copyWith(color: colors.foregroundSubtle),
                              ),
                            ),
                          ]),
                        ),
                      ),
                    ],
                  )
                : projects.isNotEmpty
                    ? ReevSidebarGroupedList(
                        scrollable: true,
                        padding:
                            const EdgeInsetsDirectional.fromSTEB(8, 8, 8, 8),
                        projects: [
                          for (final p in projects)
                            ReevSidebarProjectData(
                              id: p.id,
                              name: p.name,
                              hostTag: p.hostTag,
                              pinned: p.pinned,
                              tasks: [
                                for (final t in p.tasks)
                                  _groupTask(t, r.taskListWaitingForApproval)
                              ],
                            ),
                        ],
                        looseTasks: const [],
                        projectsLabel: r.sidebarProjects,
                        chatsLabel: r.sidebarChats,
                        selectedTaskId: selectedId,
                        onSelectTask: onOpenTask,
                        onTaskLongPress: onTaskAction,
                        onNewChat: onNewTaskInProject,
                        newChatLabel: r.sidebarNewTask,
                        moreLabel: r.commonMore,
                        onReorder: onReorderTask,
                        reorderHandleLabel: reorderHandleLabel,
                      )
                    : tasks.isEmpty
                    // Reference TaskList.tsx:454-461 prints taskList.noTasks
                    // instead of an empty scroll view, so a first run or a
                    // list the user emptied says so rather than looking broken.
                    ? Padding(
                        padding: const EdgeInsetsDirectional.fromSTEB(
                            16, 24, 16, 16),
                        child: Text(
                          r.taskListNoTasks,
                          key: const ValueKey('sb.empty'),
                          textAlign: TextAlign.center,
                          style: context.typography.sm
                              .copyWith(color: colors.foregroundSubtle),
                        ),
                      )
                    : Builder(builder: (context) {
                        // Rows 135 and 122: the recently-updated list is
                        // sectioned. Pinned sessions get their own labelled
                        // section instead of being floated to the top
                        // unlabelled (the reference's taskList.pinnedSection),
                        // and the rest are grouped by the period of their last
                        // activity (taskTimeline.today .. older).
                        final sections = sidebarSections(
                            tasks,
                            now ?? DateTime.now(),
                            SidebarSectionLabels(
                              pinned: r.taskListPinnedSection,
                              periods: {
                                SidebarPeriod.today: r.taskTimelineToday,
                                SidebarPeriod.yesterday:
                                    r.taskTimelineYesterday,
                                SidebarPeriod.thisWeek: r.taskTimelineThisWeek,
                                SidebarPeriod.lastWeek: r.taskTimelineLastWeek,
                                SidebarPeriod.thisMonth: r.taskTimelineThisMonth,
                                SidebarPeriod.lastMonth: r.taskTimelineLastMonth,
                                SidebarPeriod.older: r.taskTimelineOlder,
                              },
                            ));
                        return ListView(
                          padding:
                              const EdgeInsetsDirectional.fromSTEB(8, 8, 8, 8),
                          children: [
                            for (final s in sections) ...[
                              if (s.label != null)
                                _SectionHeader(
                                    key: ValueKey('sb.section.${s.label}'),
                                    label: s.label!),
                              for (final t in s.tasks)
                                _TaskCard(
                                  key: ValueKey('sb.task.${t.id}'),
                                  task: t,
                                  title: t.title.isEmpty
                                      ? r.taskListUntitled
                                      : t.title,
                                  selected: t.id == selectedId,
                                  onTap: () => onOpenTask(t.id),
                                  onLongPress: onTaskAction == null
                                      ? null
                                      : () => onTaskAction!(t.id),
                                ),
                            ],
                          ],
                        );
                      }),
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
      onTap: onTap,
      excludeSemantics: true,
      child: GestureDetector(
        key: const ValueKey('sb.newTask'),
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Center(
            child: DecoratedBox(
              // Deliberately the reference's *mobile* action row
              // (MobileProjectSidebarActions.tsx: rounded-xl, border-border/70,
              // bg-secondary, size-6 rounded-lg bg-primary plus square), not
              // the desktop NewTaskButtonGroup, which is primary-filled with a
              // rotating plus and a key chip. We are the phone, and we have no
              // keyboard-shortcut bindings, so no key chip.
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
      onTap: onTap,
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
/// A section label in the recently-updated list: the pinned section and the
/// period buckets. Same words and shape as the list's own band title, so a
/// section reads as a label and not as a row.
class _SectionHeader extends StatelessWidget {
  const _SectionHeader({super.key, required this.label});
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final words = label.toUpperCase();
    return Semantics(
      container: true,
      header: true,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(10, 10, 10, 4),
        child: Text(
          words,
          style: context.typography.xs.copyWith(
            color: colors.foregroundSubtle,
            fontWeight: FontWeight.w500,
            letterSpacing: hasCursiveLetters(label) ? 0 : 1.4,
          ),
        ),
      ),
    );
  }
}

class _TaskCard extends StatelessWidget {
  const _TaskCard({super.key, required this.task, required this.title, required this.selected, required this.onTap, this.onLongPress});
  final SidebarTask task;
  final String title;
  final bool selected;
  final VoidCallback onTap;
  final VoidCallback? onLongPress;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    // The badge's tap, decided once and used twice: by the status slot and by
    // the row's semantics action. Same rule as the grouped row's
    // (reevInteractionBadgePresentation): only an Ask that is not already
    // snoozed can be stopped, and only when a transport is behind it.
    final canSnooze = task.waiting &&
        task.interactionId != null &&
        task.snoozeLabel != null &&
        task.onSnoozeCountdown != null &&
        (reevInteractionBadgePresentation(
              kind: task.interactionKind,
              toolName: task.interactionToolName,
              hasAutoResolution: task.autoResolutionState != null,
              autoResolutionState: task.autoResolutionState,
              visibleAtMs: task.countdownVisibleAtMs,
              deadlineAtMs: task.countdownDeadlineAtMs,
              nowMs: 0,
            )?.canSnooze ??
            false);
    Widget _remoteGlyph(BuildContext context) => Semantics(
          label: context.r.taskListRemoteConnectionUnknown,
          child: Tooltip(
            message: context.r.taskListRemoteConnectionUnknown,
            triggerMode: TooltipTriggerMode.longPress,
            child: Icon(Icons.smartphone,
                key: const ValueKey('sb.task.remoteUnavailable'),
                size: 14,
                color: context.colors.warningSurfaceForeground),
          ),
        );
    Widget status() {
      // A session waiting on Allow/Deny outranks every other slot state: it is
      // the only one the user has to act on, and an unanswered prompt is what
      // the row must not hide. The engine clears the status itself when the
      // answer lands, so this glyph needs no timer of its own.
      if (task.waiting) {
        final glyph = ReevTaskInteractionGlyph(
          kind: task.interactionKind,
          toolName: task.interactionToolName,
          hasAutoResolution: task.autoResolutionState != null,
          autoResolutionState: task.autoResolutionState,
          visibleAtMs: task.countdownVisibleAtMs,
          deadlineAtMs: task.countdownDeadlineAtMs,
        );
        // One badge component in both row variants in the reference too
        // (task-row.tsx:186 grouped, :391 flat), so the flat card carries the
        // same tap as the grouped row.
        if (!canSnooze) return glyph;
        return ReevInteractionSnoozeTap(
          interactionId: task.interactionId!,
          label: task.snoozeLabel!,
          onSnooze: task.onSnoozeCountdown!,
          child: glyph,
        );
      }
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
            key: const ValueKey('sb.task.unread'),
            width: 7, height: 7, decoration: BoxDecoration(color: c.iconBlue, shape: BoxShape.circle));
      }
      return const SizedBox.shrink();
    }

    return Semantics(
      container: true,
      button: true,
      selected: selected,
      // The glyph is inside a row whose children semantics are excluded, so the
      // waiting words ride on the row's own label: a screen reader hears the
      // title and then why the row wants attention.
      label: task.waiting
          ? '${stripBidiControls(title)}, '
              '${stripBidiControls(task.interactionKind == ReevInteractionKind.userInput ? context.r.taskListUserInputTag : context.r.taskListWaitingForApproval)}'
          : title,
      onTap: onTap,
      onLongPress: onLongPress,
      excludeSemantics: true,
      // The row is one merged node, so the tap inside it is reached through the
      // rotor; the pointer path is debounced in the tap itself.
      customSemanticsActions: canSnooze
          ? {
              CustomSemanticsAction(label: task.snoozeLabel!):
                  () => task.onSnoozeCountdown!(task.interactionId!)
            }
          : null,
      child: GestureDetector(
        onTap: onTap,
        onLongPress: onLongPress,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          // Reference TaskList.tsx: the list is space-y-2, so each card
          // carries 4dp above and below.
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: selected ? c.selected : c.card.withValues(alpha: 0.4),
                borderRadius: BorderRadius.circular(12),
                border: Border.all(
                    color: selected ? c.border : c.border.withValues(alpha: 0.25)),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 40),
                // Reference TaskListItem.tsx: pl-2.5 pr-1 py-1.5.
                child: Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(10, 6, 4, 6),
                  child: Row(children: [
                    // TaskListItem.tsx:417 documents the fixed 16px
                    // leading slot (error > unread > spinner) that the
                    // run-summary lines leave alone, so titles share a left
                    // edge. The "every row, keep the alignment slot only"
                    // wording is ours - no reference commit carries it. The
                    // remote marker lives inside that slot for the same
                    // reason: an inline badge (:398-404) shifts the title, and
                    // a ragged left edge is worse than a lost glyph.
                    SizedBox(
                      width: 16,
                      height: 16,
                      child: Center(
                        child: task.remoteUnavailable ? _remoteGlyph(context) : status(),
                      ),
                    ),
                    const SizedBox(width: 8),
                    // Reference TaskListItem.tsx:664: the title fades out
                    // under a mask instead of ending in an ellipsis, so a
                    // truncated title never shows a clipped glyph. Mask width
                    // is fixed in px, not a percentage, so a short title is
                    // not faded for no reason.
                    Expanded(
                      child: LayoutBuilder(builder: (ctx, cons) {
                        final rtl = Directionality.of(context) == TextDirection.rtl;
                        final fade = (24 / cons.maxWidth).clamp(0.0, 1.0);
                        return ShaderMask(
                          blendMode: BlendMode.dstIn,
                          shaderCallback: (r) => LinearGradient(
                            begin: rtl ? Alignment.centerRight : Alignment.centerLeft,
                            end: rtl ? Alignment.centerLeft : Alignment.centerRight,
                            colors: const [Color(0xFF000000), Color(0x00000000)],
                            stops: [1 - fade, 1],
                          ).createShader(r),
                          child: Text(title,
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.clip,
                              style: context.typography.base.copyWith(color: c.foreground)),
                        );
                      }),
                    ),
                    // The relative time the reference always shows on a row
                    // (TaskListItem.tsx:442, drawn at :779 and :873); the
                    // grouped row already carried it
                    // (reev_sidebar.dart:268-275), the flat list dropped it
                    // (report row 136). Same style as the grouped row so the
                    // two lists do not disagree.
                    if (task.time != null) ...[
                      const SizedBox(width: 8),
                      Text(
                        task.time!,
                        key: const ValueKey('sb.task.time'),
                        style: context.typography.xs.copyWith(
                          color: reevLegibleText(c.foregroundSubtlest,
                              c.sidebar, c.foreground),
                        ),
                      ),
                    ],
                    // Reference TaskListItem.tsx:433-438 with the `·` before
                    // the counts. Fixed-width, right-aligned column: the
                    // numbers keep their trailing edge as the title truncates,
                    // so nothing shifts between rows.
                    if (task.added > 0 || task.removed > 0) ...[
                      const SizedBox(width: 8),
                      // 92 is the column's MINIMUM, not its width: at 1.0 and
                      // 1.3 text scale "· +128 -41" fits in 92 and every row
                      // shares the same trailing edge. At 1.6 it is 1.1 px
                      // wider than 92 and at 2.0 23 px wider, so a fixed box
                      // overflowed the card (RenderFlex overflow, measured
                      // 2026-12-06). Growing instead of overflowing costs the
                      // title that width, which it gives up anyway when it
                      // truncates.
                      ConstrainedBox(
                        constraints: const BoxConstraints(minWidth: 92),
                        child: Row(
                            mainAxisSize: MainAxisSize.min,
                            mainAxisAlignment: MainAxisAlignment.end,
                            children: [
                              Text('· ',
                                  style: context.typography.base
                                      .copyWith(color: c.foregroundSubtle)),
                              if (task.added > 0)
                                Text('+${task.added}',
                                    key: const ValueKey('sb.task.diffAdded'),
                                    style: context.typography.base
                                        .copyWith(color: c.diffAdded)),
                              if (task.added > 0 && task.removed > 0)
                                const SizedBox(width: 4),
                              if (task.removed > 0)
                                Text('-${task.removed}',
                                    key: const ValueKey('sb.task.diffRemoved'),
                                    style: context.typography.base
                                        .copyWith(color: c.diffRemoved)),
                            ]),
                      ),
                    ],
                    if (task.pinned)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(start: 6),
                        child: Icon(Icons.push_pin, size: 14, color: c.foregroundSubtle),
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

class _IconTap extends StatelessWidget {
  const _IconTap({
    super.key,
    required this.label,
    required this.icon,
    required this.onTap,
    this.pressScale = false,
  });
  final String label;
  final IconData icon;
  final VoidCallback onTap;

  /// Whether the icon scales while held. The scale is ours: no version of the
  /// reference has a mobile project-sidebar header (no file of that name in any
  /// of its sync commits), so nothing there scales on press. Our three header
  /// buttons scale; our footer settings button and row actions do not.
  final bool pressScale;
  @override
  Widget build(BuildContext context) => Semantics(
        container: true,
        button: true,
        label: label,
        onTap: onTap,
        excludeSemantics: true,
        child: GestureDetector(
          onTap: onTap,
          behavior: HitTestBehavior.opaque,
          // Our press scale snaps rather than animating, which is a choice of
          // ours, not a port: no reference version has this header. The hit
          // area stays 48x48; the icon is what scales.
          child: pressScale
              ? ReevPressScale(
                  pressedScale: 0.95,
                  child: SizedBox(
                    width: 48,
                    height: 48,
                    child: Icon(icon,
                        size: 20, color: context.colors.foregroundSubtle),
                  ),
                )
              : SizedBox(
                  width: 48,
                  height: 48,
                  child:
                      Icon(icon, size: 20, color: context.colors.foregroundSubtle),
                ),
        ),
      );
}


/// The sessions index is in error: one destructive line with Retry, drawn
/// under the header band. The rows that already loaded keep their place
/// (reference project-sidebar/index.tsx:419-423 keeps the list and adds the
/// alert line), so a failed refresh reads as "this list may be stale" rather
/// than as an empty sidebar.
class _IndexErrorNotice extends StatelessWidget {
  const _IndexErrorNotice({required this.message, required this.retry, this.onRetry});
  final String message;
  final String retry;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 8, 0),
        child: Row(children: [
          Expanded(
            child: Text(
              message,
              key: const ValueKey('sb.indexError'),
              style: context.typography.sm.copyWith(color: colors.destructive),
            ),
          ),
          if (onRetry != null)
            TextButton(
              key: const ValueKey('sb.indexRetry'),
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: onRetry,
              child: Text(retry),
            ),
        ]),
      ),
    );
  }
}
