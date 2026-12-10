/// Projects: the folders the person's sessions are grouped by, and the two things this screen does
/// to them - remove a project, and restore a removed one.
///
/// What this section is not: it does not offer to delete the project's sessions or the engine's data
/// for it. The reference puts that behind a checkbox in the same dialog; here there is no checkbox
/// and no disabled placeholder for one, because a control that cannot be honoured is worse than a
/// control that is not there.
///
/// Four rules the widget follows:
///   - a project is removed, never its sessions. The dialog says so, and the repository's delete is a
///     soft delete of the project row (`deleted=1, deleted_at`), so the sessions keep their files.
///   - the count in the confirm dialog is read at the click, not at the render. A row rendered a
///     minute ago can carry a count that has since changed, and a dialog that named the stale number
///     would be asking the person to agree to something the removal does not do. When that read
///     fails, the screen says removal is unavailable and opens no dialog: a number it does not have
///     is not a number it can show.
///   - the confirm dialog is the only way to remove, and it names the project and its session count.
///     There is no swipe, no long-press and no menu item, so a removal is always a sentence someone
///     read.
///   - with no route at all (web, desktop, a fixture) there is no list: a control with nowhere to go
///     is not a control, and an empty list would be a claim that there are no projects.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/project_management_wire.dart';
import '../widgets/parts.dart';
import 'common.dart';

enum _Phase { loading, ready, failed, noRoute }

class ProjectsSection extends StatefulWidget {
  const ProjectsSection({super.key, required this.scope, this.now});

  final SectionScope scope;

  /// Test seam: the epoch milliseconds the relative times are measured from. Null reads the clock.
  final int? now;

  @override
  State<ProjectsSection> createState() => _ProjectsSectionState();
}

class _ProjectsSectionState extends State<ProjectsSection> {
  _Phase _phase = _Phase.loading;
  List<ManagedProject> _projects = const [];
  List<ManagedProject> _removed = const [];
  final TextEditingController _search = TextEditingController();
  ProjectSort _sort = ProjectSort.lastActive;
  bool _busy = false;
  String? _note;
  bool _noteIsError = false;

  /// The project the last removal took out, so the note can offer its undo. Only the most recent one
  /// is offered: the note is one line, and a list of undos is a second screen's worth of state.
  ManagedProject? _undo;

  bool _showRemoved = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  ProjectManagementWire? get _wire => widget.scope.env.projectManagementWire;

  int get _nowMs => widget.now ?? DateTime.now().millisecondsSinceEpoch;

  Future<void> _load() async {
    final wire = _wire;
    if (wire == null) {
      setState(() => _phase = _Phase.noRoute);
      return;
    }
    setState(() => _phase = _Phase.loading);
    try {
      final snap = await wire.read();
      if (!mounted) return;
      setState(() {
        _projects = snap.projects;
        _removed = snap.removed;
        _phase = _Phase.ready;
      });
    } on Object {
      if (!mounted) return;
      setState(() => _phase = _Phase.failed);
    }
  }

  /// Replace the rows with a fresh tree without blanking the list first: the person is looking at
  /// this list while it is being re-read, and a flash to "loading" reads as a failure.
  Future<void> _refresh() async {
    final wire = _wire;
    if (wire == null) return;
    try {
      final snap = await wire.read();
      if (!mounted) return;
      setState(() {
        _projects = snap.projects;
        _removed = snap.removed;
        _phase = _Phase.ready;
      });
    } on Object {
      if (!mounted) return;
      setState(() {
        _note = widget.scope.l.settingsProjectsLoadFailed;
        _noteIsError = true;
      });
    }
  }

  Future<void> _remove(ManagedProject row) async {
    final l = widget.scope.l;
    final wire = _wire;
    if (wire == null || _busy) return;

    // Read first, then ask. This is the count the dialog shows, and it is the count at the moment of
    // the click - not the one the row was rendered with.
    setState(() {
      _busy = true;
      _note = null;
      _noteIsError = false;
    });
    ProjectTreeSnapshot fresh;
    try {
      fresh = await wire.read();
    } on Object {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _note = l.settingsProjectsRemovalUnavailable;
        _noteIsError = true;
      });
      return;
    }
    if (!mounted) return;
    final target = fresh.byId(row.id);
    if (target == null) {
      // The tree we just read does not have it: the row on screen was stale, so there is nothing to
      // confirm and nothing to remove.
      setState(() {
        _busy = false;
        _projects = fresh.projects;
        _removed = fresh.removed;
        _note = l.settingsProjectsAlreadyGone;
        _noteIsError = false;
      });
      return;
    }

    setState(() => _busy = false);
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsProjectsRemoveTitle),
        content: Text(
          l.settingsProjectsRemoveDescription(
            target.name,
            l.settingsProjectsSessionsCount(target.sessions),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l.commonCancel),
          ),
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l.settingsProjectsRemove),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;

    setState(() => _busy = true);
    try {
      await wire.remove(target.id);
    } on Object {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _note = l.settingsProjectsRemoveFailed;
        _noteIsError = true;
      });
      await _refresh();
      return;
    }
    if (!mounted) return;
    setState(() {
      _busy = false;
      _undo = target;
      _note = l.settingsProjectsRemoved(target.name);
      _noteIsError = false;
    });
    await _refresh();
  }

  Future<void> _restore(ManagedProject row) async {
    final l = widget.scope.l;
    final wire = _wire;
    if (wire == null || _busy) return;
    setState(() {
      _busy = true;
      _note = null;
      _noteIsError = false;
    });
    try {
      await wire.restore(row);
    } on Object {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _note = l.settingsProjectsRestoreFailed;
        _noteIsError = true;
      });
      return;
    }
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (_undo?.id == row.id) _undo = null;
      _note = l.settingsProjectsRestored(row.name);
      _noteIsError = false;
    });
    await _refresh();
  }

  String? _lastActive(ManagedProject row) {
    final at = row.lastActiveAt;
    if (at == null || at <= 0) return null;
    final l = widget.scope.l;
    final delta = _nowMs - at;
    if (delta < 60 * 1000) return l.commonJustNow;
    if (delta < 60 * 60 * 1000) return l.commonMinutesAgo(delta ~/ (60 * 1000));
    if (delta < 24 * 60 * 60 * 1000) return l.commonHoursAgo(delta ~/ (60 * 60 * 1000));
    final days = delta ~/ (24 * 60 * 60 * 1000);
    if (days == 1) return l.commonYesterday;
    return l.commonDaysAgo(days);
  }

  String _rootsLabel(ManagedProject row) {
    final l = widget.scope.l;
    final primary = row.primaryRoot;
    if (primary == null) return l.settingsProjectsNoRoot;
    if (row.roots.length == 1) return primary;
    return '$primary  ·  ${l.settingsProjectsRootsCount(row.roots.length)}';
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;

    if (_phase == _Phase.noRoute) {
      return Text(
        l.settingsProjectsLocalOnly,
        style: t.base.copyWith(color: c.foregroundSubtle),
      );
    }
    if (_phase == _Phase.loading) {
      return Text(
        l.settingsProjectsLoading,
        style: t.base.copyWith(color: c.foregroundSubtle),
      );
    }
    if (_phase == _Phase.failed) {
      return Row(
        children: [
          Expanded(
            child: Text(
              _note ?? l.settingsProjectsLoadFailed,
              style: t.base.copyWith(color: c.destructive),
            ),
          ),
          SettingsPillButton(label: l.commonRetry, onPressed: _load),
        ],
      );
    }

    final rows = selectProjects(
      _projects,
      query: _search.text,
      sort: _sort,
    );
    final searching = _search.text.trim().isNotEmpty;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          l.settingsProjectsDescription,
          style: t.base.copyWith(color: c.foregroundSubtle),
        ),
        const SizedBox(height: 12),
        Row(
          children: [
            Expanded(
              child: SettingsSearchField(
                controller: _search,
                hint: l.settingsProjectsSearchHint,
                clearLabel: l.settingsProjectsClearSearch,
                onChanged: (_) => setState(() {}),
              ),
            ),
            const SizedBox(width: 8),
            SettingsSelect<ProjectSort>(
              // A width, not a flex: the select's own row carries an Expanded label, so it needs a
              // bounded box and cannot be a flexible child itself.
              width: 148,
              value: _sort,
              semanticLabel: l.settingsProjectsSortLabel,
              options: [
                (value: ProjectSort.lastActive, label: l.settingsProjectsSortLastActive),
                (value: ProjectSort.name, label: l.settingsProjectsSortName),
                (value: ProjectSort.sessions, label: l.settingsProjectsSortSessions),
              ],
              onChanged: (v) => setState(() => _sort = v),
            ),
          ],
        ),
        if (_note != null) ...[
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: Text(
                  _note!,
                  style: t.sm.copyWith(
                    color: _noteIsError ? c.destructive : c.foregroundSubtle,
                  ),
                ),
              ),
              if (_undo != null && !_noteIsError)
                SettingsPillButton(
                  label: l.settingsProjectsUndo,
                  onPressed: _busy ? null : () => _restore(_undo!),
                ),
            ],
          ),
        ],
        const SizedBox(height: 16),
        if (rows.isEmpty)
          SettingsEmpty(
            icon: Icons.folder_outlined,
            title: searching
                ? l.settingsProjectsEmptySearch
                : l.settingsProjectsEmpty,
          )
        else
          SettingsResourceGroup(
            title: l.settingsProjectsTitle,
            count: rows.length,
            children: [
              for (final row in rows)
                SettingsResourceRow(
                  title: row.name,
                  subtitle: _rootsLabel(row),
                  badges: [
                    _Fact(
                      label: l.settingsProjectsSessionsCount(row.sessions),
                    ),
                    if (_lastActive(row) case final active?)
                      _Fact(label: active),
                  ],
                  trailing: SettingsPillButton(
                    label: l.settingsProjectsRemove,
                    destructive: true,
                    onPressed: _busy ? null : () => _remove(row),
                  ),
                ),
            ],
          ),
        if (_removed.isNotEmpty) ...[
          const SizedBox(height: 16),
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: SettingsPillButton(
              label: l.settingsProjectsRemovedSection(_removed.length),
              icon: _showRemoved ? Icons.expand_less : Icons.expand_more,
              onPressed: () => setState(() => _showRemoved = !_showRemoved),
            ),
          ),
          if (_showRemoved) ...[
            const SizedBox(height: 8),
            SettingsResourceGroup(
              title: l.settingsProjectsRemovedTitle,
              count: _removed.length,
              children: [
                for (final row in _removed)
                  SettingsResourceRow(
                    title: row.name,
                    subtitle: _rootsLabel(row),
                    trailing: SettingsPillButton(
                      label: l.settingsProjectsRestore,
                      onPressed: _busy ? null : () => _restore(row),
                    ),
                  ),
              ],
            ),
          ],
        ],
      ],
    );
  }
}

/// A quiet fact under a row title: the session count, the last-active time. Rendered as a badge so
/// the row's own line stays the project's name and folders.
class _Fact extends StatelessWidget {
  const _Fact({required this.label});
  final String label;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Text(label, style: t.sm.copyWith(color: c.foregroundSubtle));
  }
}
