import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../shell/markdown_context.dart' show notifyToast;

/// Mobile task context menu (original TaskListItemContextMenu is a right-click
/// menu; on phones it is a long-press bottom sheet). Order follows the
/// reference menu: rename (renameSession), pin/archive
/// (setSessionPinned/setSessionArchived), mark as unread, copy session ID,
/// delete (deleteSession). Mark as unread is the one entry with no hub
/// command (reference: setTaskUnread / mark-read with expectedUnreadAt), so it
/// sets the sidebar's local unread flag (markSessionUnread) and the dot is
/// gone on a cold start where the reference still shows it.
///
/// The reference menu also has: copy task path, copy log path, view model
/// trajectory and report issue. Those four cannot work here yet - the two paths
/// read taskSessionFile.path / taskNativeSessionLogFile.path, which no index
/// field and no RPC returns (see the note on the copy-path entry below);
/// ModelTrajectorySheet exists but nothing in the app produces its records; and
/// there is no feedback surface while the hub's feedback channel refuses the
/// server-coupled commands. Absent, not inert.
Future<void> showTaskActionsSheet({
  required BuildContext context,
  required String taskId,
  required String title,
  required Future<void> Function(String newTitle) onRename,
  Future<void> Function()? onDelete,
  bool pinned = false,
  Future<void> Function(bool pinned)? onPin,
  Future<void> Function()? onArchive,
  void Function()? onMarkUnread,

  /// Row 105's two entries that have a real destination in this app: the
  /// workspace in the Files tab, and the provider configuration. Each is drawn
  /// only when given, so a host that cannot answer never shows a dead row.
  ///
  /// "Open in File Manager" lands in our own file manager rather than the
  /// system one: the app has no channel to an OS file manager and Android has
  /// no reliable way to hand a directory to another app, so the Files tab
  /// (whose root is the workspace) is the honest destination.
  void Function()? onOpenInFileManager,
  void Function()? onGoToConfig,

  /// Opens the model trajectory sheet for this task (the reference's "model trajectory" item,
  /// TaskActionMenuContent.tsx:210-222). Null hides the row: a menu entry that cannot open anything
  /// is worse than no entry.
  void Function()? onModelTrajectory,
  String? workspacePath,
}) {
  final r = context.r;
  final colors = context.colors;
  final typography = context.typography;
  return showModalBottomSheet<void>(
    context: context,
    backgroundColor: colors.menu,
    shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    builder: (sheetCtx) => SafeArea(
        child: SingleChildScrollView(
          // Eight rows plus the title do not fit a short screen
          // (landscape, or the keyboard up): scroll, do not overflow.
          child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(16, 14, 16, 6),
              child: Text(
                title.isEmpty ? r.taskListUntitled : title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: typography.sm.copyWith(color: colors.foregroundSubtle),
              ),
            ),
            _ActionRow(
              key: const ValueKey('taskctx.rename'),
              icon: Icons.edit_outlined,
              label: r.taskListRename,
              onTap: () {
                Navigator.of(sheetCtx).pop();
                showTaskRenameDialog(
                    context: context, initial: title, onConfirm: onRename);
              },
            ),
            if (onPin != null)
              _ActionRow(
                key: const ValueKey('taskctx.pin'),
                icon: pinned ? Icons.push_pin : Icons.push_pin_outlined,
                label: pinned ? r.taskListUnpin : r.taskListPin,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onPin(!pinned).catchError((_) => notifyToast(r.cmdNotSupportedYet));
                },
              ),
            if (onArchive != null)
              _ActionRow(
                key: const ValueKey('taskctx.archive'),
                icon: Icons.archive_outlined,
                label: r.taskListArchive,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onArchive().catchError((_) => notifyToast(r.cmdNotSupportedYet));
                },
              ),
            if (onMarkUnread != null)
              _ActionRow(
                key: const ValueKey('taskctx.markUnread'),
                icon: Icons.mark_email_unread_outlined,
                label: r.taskListMarkAsUnread,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onMarkUnread();
                },
              ),
            // Reference `appHeader.copyPath` (copyPath item, task.workspacePath).
            // The other two path items - copy task path, copy log path - read
            // taskSessionFile.path / taskNativeSessionLogFile.path, which the
            // host resolves on its own filesystem. Our index has no such field
            // (SessionSummary, backend/crates/reev-index/src/types.rs:104-138)
            // and no RPC returns one, so those two are absent rather than
            // showing a path this app invented.
            if (workspacePath != null && workspacePath.isNotEmpty)
              _ActionRow(
                key: const ValueKey('taskctx.copyWorkspacePath'),
                icon: Icons.folder_outlined,
                label: r.appHeaderCopyPath,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  Clipboard.setData(ClipboardData(text: workspacePath));
                  notifyToast(r.startupGlobalCopied);
                },
              ),
            if (onOpenInFileManager != null)
              _ActionRow(
                key: const ValueKey('taskctx.fileManager'),
                icon: Icons.folder_open,
                label: r.appHeaderOpenInFileManager,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onOpenInFileManager();
                },
              ),
            if (onGoToConfig != null)
              _ActionRow(
                key: const ValueKey('taskctx.providerConfig'),
                icon: Icons.settings_outlined,
                label: r.appHeaderGoToProviderConfig,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onGoToConfig();
                },
              ),
            _ActionRow(
              key: const ValueKey('taskctx.copySessionId'),
              icon: Icons.copy_outlined,
              label: r.appHeaderCopySessionId,
              onTap: () {
                Navigator.of(sheetCtx).pop();
                Clipboard.setData(ClipboardData(text: taskId));
                notifyToast(r.startupGlobalCopied);
              },
            ),
            // No delete here. The reference's row menu archives and nothing
            // else (TaskActionMenuContent.tsx:109-121); permanent delete lives
            // only behind Archives' own confirm (ArchiveGroupCard.tsx:138),
            // because a purge cannot be undone - archive is the reversible
            // answer to "I do not want this in my list". [onDelete] stays on the
            // signature for a surface that asks for it deliberately.
            const SizedBox(height: 6),
          ],
      ),
        ),

    ),
  );
}

class _ActionRow extends StatelessWidget {
  const _ActionRow(
      {super.key,
      required this.icon,
      required this.label,
      required this.onTap,
      this.destructive = false});
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final bool destructive;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final color = destructive ? colors.destructive : colors.foreground;
    return InkWell(
      onTap: onTap,
      child: Container(
        constraints: const BoxConstraints(minHeight: 48),
        padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
        child: Row(children: [
          Icon(icon, size: 20, color: color),
          const SizedBox(width: 12),
          Expanded(
            child: Text(label,
                style: context.typography.base.copyWith(color: color)),
          ),
        ]),
      ),
    );
  }
}

/// Original TaskRenameDialog: title, single input, cancel + confirm. Enter on
/// the input confirms (IME-composition safe: only when the value changed).
Future<void> showTaskRenameDialog({
  required BuildContext context,
  required String initial,
  required Future<void> Function(String newTitle) onConfirm,
}) {
  final r = context.r;
  final controller = TextEditingController(text: initial);
  return showDialog<void>(
    context: context,
    builder: (dialogCtx) {
      var busy = false;
      return StatefulBuilder(
        builder: (ctx, setState) {
          Future<void> confirm() async {
            final v = controller.text.trim();
            if (busy || v.isEmpty || v == initial.trim()) {
              Navigator.of(ctx).pop();
              return;
            }
            setState(() => busy = true);
            try {
              await onConfirm(v);
              if (ctx.mounted) Navigator.of(ctx).pop();
            } catch (_) {
              if (ctx.mounted) {
                setState(() => busy = false);
                notifyToast(r.taskListRenameFailed);
              }
            }
          }

          final colors = ctx.colors;
          return AlertDialog(
            backgroundColor: colors.menu,
            title: Text(r.taskListRename, style: ctx.typography.lg),
            content: ReevTextField(
              controller: controller,
              hint: r.taskListRenamePlaceholder,
              onSubmitted: (_) => confirm(),
            ),
            actions: [
              TextButton(
                onPressed: busy ? null : () => Navigator.of(ctx).pop(),
                child: Text(r.commonCancel),
              ),
              FilledButton(
                onPressed: busy ? null : () => confirm(),
                child: Text(r.commonConfirm),
              ),
            ],
          );
        },
      );
    },
  );
}

/// Delete confirmation. The original deletes from the session header with a
/// destructive confirm; the list context menu keeps the same two-step.
Future<void> showTaskDeleteDialog({
  required BuildContext context,
  required String title,
  required Future<void> Function() onConfirm,
}) {
  final r = context.r;
  return showDialog<void>(
    context: context,
    builder: (dialogCtx) {
      var busy = false;
      return StatefulBuilder(
        builder: (ctx, setState) {
          Future<void> confirm() async {
            if (busy) return;
            setState(() => busy = true);
            try {
              await onConfirm();
              if (ctx.mounted) Navigator.of(ctx).pop();
            } catch (_) {
              if (ctx.mounted) {
                setState(() => busy = false);
                notifyToast(r.taskListDeleteFailed);
              }
            }
          }

          final colors = ctx.colors;
          return AlertDialog(
            backgroundColor: colors.menu,
            title: Text(r.v4PaneDeleteSession, style: ctx.typography.lg),
            content: Text(
              title.isEmpty ? r.taskListUntitled : title,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: ctx.typography.base
                  .copyWith(color: colors.foregroundSubtle),
            ),
            actions: [
              TextButton(
                onPressed: busy ? null : () => Navigator.of(ctx).pop(),
                child: Text(r.commonCancel),
              ),
              FilledButton(
                style: FilledButton.styleFrom(
                    backgroundColor: colors.destructive,
                    foregroundColor: colors.destructiveForeground),
                onPressed: busy ? null : () => confirm(),
                child: Text(r.commonDelete),
              ),
            ],
          );
        },
      );
    },
  );
}
