import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../strings.dart';
import 'common.dart';

/// Mobile extra (not in the original): swipe toward the end edge to run an
/// action (stage / unstage). The row never leaves the list, the host updates
/// the data. Direction follows the ambient text direction, so it mirrors in
/// RTL. Screen readers get a custom action instead of the gesture.
class GitSwipeActionRow extends StatelessWidget {
  const GitSwipeActionRow({
    super.key,
    required this.id,
    required this.label,
    required this.icon,
    required this.onTrigger,
    required this.child,
  });
  final String id;
  final String label;
  final IconData icon;
  final VoidCallback onTrigger;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Semantics(
      customSemanticsActions: {CustomSemanticsAction(label: label): onTrigger},
      child: Dismissible(
        key: ValueKey('swipe:$id'),
        direction: DismissDirection.startToEnd,
        dismissThresholds: const {DismissDirection.startToEnd: 0.35},
        confirmDismiss: (_) async {
          onTrigger();
          return false;
        },
        background: Container(
          color: colors.selected,
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s4,
          ),
          alignment: AlignmentDirectional.centerStart,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 18, color: colors.foreground),
              const SizedBox(width: 8),
              Text(label, style: t.base.copyWith(color: colors.foreground)),
            ],
          ),
        ),
        child: child,
      ),
    );
  }
}

/// A saved checkpoint (the shell maps the git-checkpoint service onto this).
class GitCheckpoint {
  const GitCheckpoint({
    required this.id,
    required this.label,
    this.createdAtMs,
    this.fileCount = 0,
    this.added = 0,
    this.removed = 0,
  });
  final String id;
  final String label;
  final int? createdAtMs;
  final int fileCount;
  final int added;
  final int removed;
}

/// Checkpoint timeline: one pill strip per checkpoint, newest first, restore
/// on tap. Pure UI: restore confirmation belongs to the host.
class GitCheckpointTimeline extends StatelessWidget {
  const GitCheckpointTimeline({
    super.key,
    required this.checkpoints,
    required this.onRestore,
    this.selectedId,
  });
  final List<GitCheckpoint> checkpoints;
  final ValueChanged<GitCheckpoint> onRestore;
  final String? selectedId;

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    if (checkpoints.isEmpty) {
      return Padding(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
        child: Center(
          child: Text(
            strings.t('git.checkpoint.empty'),
            style: t.base.copyWith(color: colors.foregroundSubtle),
          ),
        ),
      );
    }
    return ReevPillList(
      label: strings.t('git.checkpoint.title'),
      children: [
        for (final c in checkpoints)
          ReevPillRow(
            title: c.label,
            selected: c.id == selectedId,
            onTap: () => onRestore(c),
            leading: const Icon(Icons.history),
            subtitle: [
              if (c.createdAtMs != null) strings.commitTime(c.createdAtMs),
              strings.t('git.checkpoint.files', {
                'files': strings.files(c.fileCount),
              }),
            ].join('  '),
            trailing: GitStats(
              added: c.added,
              removed: c.removed,
              strings: strings,
              mono: false,
            ),
            semanticLabel: '${strings.t('git.checkpoint.restore')}: ${c.label}',
          ),
      ],
    );
  }
}
