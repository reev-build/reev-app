import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../shell/markdown_context.dart' show notifyToast;

/// Mobile task context menu (original TaskListItemContextMenu is a right-click
/// menu; on phones it is a long-press bottom sheet). Rows in the reference's
/// order (TaskActionMenuContent.tsx): rename (renameSession), pin/unpin
/// (setSessionPinned), archive (setSessionArchived), mark as unread, copy path,
/// copy task path, copy log path, open in file manager, provider config, copy
/// session ID. Mark as unread sends `setSessionUnread {unread: true}`
/// (reference: setTaskUnread, mark-read with expectedUnreadAt) and shows the
/// dot while the answer is out; an older hub refuses the command and the dot is
/// rolled back rather than left up on our word.
///
/// The two path rows are host-derived, not invented: SessionSummary carries
/// session_file_path and event_log_path
/// (backend/crates/reev-index/src/types.rs:160,163); the projection fills both
/// from the sessions root (projection.rs:166-167) and the Android host sets them
/// per session (reev-android/src/lib.rs:1100-1101). Each row draws only when its
/// path arrived, so a host that does not carry one shows no dead row.
///
/// View model trajectory is the reference's own row, drawn last where the
/// reference draws it (TaskActionMenuContent.tsx:210-222: the
/// `onViewModelTrajectory` item, labelled taskList.viewModelTrajectory), and it
/// opens the sheet fed by `session/trajectory` (connected_sidebar.dart
/// `_openModelTrajectory`). One reference row stays out: report issue, because
/// there is no feedback surface while the hub's feedback channel refuses the
/// server-coupled commands.
///
/// No delete row: the reference's row menu archives and nothing else
/// (TaskActionMenuContent.tsx:109-121) and a purge cannot be undone, so archive
/// is the reversible answer to "I do not want this in my list". [onDelete] stays
/// on the signature for a surface that asks for it deliberately.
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
  String? taskFilePath,
  String? logFilePath,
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
            // The reference's three path items, in its order
            // (TaskActionMenuContent.tsx:157-185): copyPath (task.workspacePath),
            // copyTaskPath (taskSessionFile.path), copyLogPath
            // (taskNativeSessionLogFile.path). The last two are host-derived on
            // our side too - SessionSummary.session_file_path / event_log_path
            // (backend/crates/reev-index/src/types.rs:160,163), filled from the
            // sessions root (projection.rs:166-167) and set per session by the
            // Android host (reev-android/src/lib.rs:1100-1101) - so each row
            // draws only when its path arrived, and never copies an empty
            // string.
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
            if (taskFilePath != null && taskFilePath.isNotEmpty)
              _ActionRow(
                key: const ValueKey('taskctx.copyTaskPath'),
                icon: Icons.description_outlined,
                label: r.appHeaderCopyTaskPath,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  Clipboard.setData(ClipboardData(text: taskFilePath));
                  notifyToast(r.startupGlobalCopied);
                },
              ),
            if (logFilePath != null && logFilePath.isNotEmpty)
              _ActionRow(
                key: const ValueKey('taskctx.copyLogPath'),
                icon: Icons.receipt_long_outlined,
                label: r.appHeaderCopyLogPath,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  Clipboard.setData(ClipboardData(text: logFilePath));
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
            // The reference's trajectory row, after copy session id and the
            // provider config and in its own group (TaskActionMenuContent.tsx:210-222).
            // It reads `session/trajectory` for this session, so it needs nothing
            // but the id; drawn only when a caller can actually open it.
            if (onModelTrajectory != null)
              _ActionRow(
                key: const ValueKey('taskctx.modelTrajectory'),
                icon: Icons.timeline,
                label: r.taskListViewModelTrajectory,
                onTap: () {
                  Navigator.of(sheetCtx).pop();
                  onModelTrajectory();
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
      required this.onTap});
  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final color = context.colors.foreground;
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
