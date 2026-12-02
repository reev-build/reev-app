/// Workflow permission surfaces, ported from the originals:
/// WorkflowPermissionHoles (verbatim structure) plus the workflow string
/// table; WorkflowPermissionBlock / SaveWorkflowPermissionBlock follow once
/// their input readers and the timeline family land in the source drop.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';

/// One open hole on the workflow timeline (causalityGraph.holes[]).
class WorkflowPermissionHole {
  const WorkflowPermissionHole({required this.siteId, required this.name});
  final String siteId;
  final String name;
}

/// Original WorkflowPermissionHoles: open holes as chips (pen icon + name;
/// type stays off the UI) plus the pause note. Absent entirely with no
/// holes.
class WorkflowPermissionHoles extends StatelessWidget {
  const WorkflowPermissionHoles({super.key, required this.holes});
  final List<WorkflowPermissionHole> holes;

  @override
  Widget build(BuildContext context) {
    if (holes.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final colors = context.colors;
    return Wrap(
      key: const Key('workflow-permission-holes'),
      crossAxisAlignment: WrapCrossAlignment.center,
      spacing: 8,
      runSpacing: 4,
      children: [
        Text(s.t('wfHolesLabel'),
            style:
                TextStyle(fontSize: 12, color: colors.foregroundSubtlest)),
        for (final hole in holes)
          Container(
            key: Key('workflow-permission-hole-${hole.siteId}'),
            height: 24,
            padding: const EdgeInsets.symmetric(horizontal: 8),
            decoration: BoxDecoration(
              color: colors.surface,
              borderRadius: BorderRadius.circular(6),
              border: Border.all(color: colors.border),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.edit_outlined,
                    size: 14, color: colors.foregroundSubtle),
                const SizedBox(width: 6),
                Flexible(
                  child: Text(hole.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                          fontSize: 12, color: colors.foreground)),
                ),
              ],
            ),
          ),
        Text(s.t('wfHolesNote'),
            style:
                TextStyle(fontSize: 12, color: colors.foregroundSubtlest)),
      ],
    );
  }
}
