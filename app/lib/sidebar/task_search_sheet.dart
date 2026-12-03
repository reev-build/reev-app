import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import 'sidebar.dart';

/// Original TaskSearchDialog, mobile form: a full-height sheet with a search
/// field on top and title-filtered task rows below (the desktop dialog ranks
/// snippets; the phone shell filters titles only, matching the original
/// narrow-remote behavior of hiding unsupported actions).
Future<void> showTaskSearchSheet({
  required BuildContext context,
  required List<SidebarProject> projects,
  required List<SidebarTask> looseTasks,
  required void Function(String taskId) onOpenTask,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: context.colors.background,
    shape: RoundedRectangleBorder(
        borderRadius:
            BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    builder: (sheetCtx) => _TaskSearchSheet(
      projects: projects,
      looseTasks: looseTasks,
      onOpenTask: (id) {
        Navigator.of(sheetCtx).pop();
        onOpenTask(id);
      },
    ),
  );
}

class _TaskSearchSheet extends StatefulWidget {
  const _TaskSearchSheet({
    required this.projects,
    required this.looseTasks,
    required this.onOpenTask,
  });
  final List<SidebarProject> projects;
  final List<SidebarTask> looseTasks;
  final void Function(String taskId) onOpenTask;

  @override
  State<_TaskSearchSheet> createState() => _TaskSearchSheetState();
}

class _TaskSearchSheetState extends State<_TaskSearchSheet> {
  final _controller = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  List<({SidebarTask task, String? project})> get _results {
    final q = _query.trim().toLowerCase();
    final all = <({SidebarTask task, String? project})>[
      for (final p in widget.projects)
        for (final t in p.tasks) (task: t, project: p.name),
      for (final t in widget.looseTasks) (task: t, project: null),
    ];
    if (q.isEmpty) return all;
    return all
        .where((e) =>
            e.task.title.toLowerCase().contains(q) ||
            (e.project?.toLowerCase().contains(q) ?? false))
        .toList();
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final results = _results;
    return SafeArea(
      child: SizedBox(
        height: MediaQuery.of(context).size.height * 0.85,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(12, 12, 12, 8),
              child: ReevTextField(
                key: const ValueKey('tasksearch.input'),
                controller: _controller,
                hint: r.commandCenterOpen,
                onChanged: (v) => setState(() => _query = v),
              ),
            ),
            Expanded(
              child: results.isEmpty
                  ? Center(
                      child: Text(
                        r.taskSearchNoResults,
                        style: context.typography.sm
                            .copyWith(color: colors.foregroundSubtle),
                      ),
                    )
                  : ListView.builder(
                      padding: const EdgeInsetsDirectional.fromSTEB(8, 0, 8, 8),
                      itemCount: results.length,
                      itemBuilder: (context, i) {
                        final e = results[i];
                        return ReevSidebarTaskRow(
                          key: ValueKey('tasksearch.${e.task.id}'),
                          title: e.task.title.isEmpty
                              ? r.taskListUntitled
                              : e.task.title,
                          time: e.task.time,
                          status: e.task.statusColor,
                          unread: e.task.unread,
                          projectName: e.project,
                          onTap: () => widget.onOpenTask(e.task.id),
                        );
                      },
                    ),
            ),
          ],
        ),
      ),
    );
  }
}
