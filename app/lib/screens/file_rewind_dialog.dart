/// The rewind preview dialog, ported from the reference's
/// v4/ConversationFileRewindDialog.tsx.
///
/// One widget, two variants, exactly as the reference splits them:
///
/// - [FileRewindDialogVariant.fileRewind] is the turn's change-summary entry: it
///   lists the safe files with their operation counts, the unsafe ones with the
///   host's reason, the ignored ones when there are any, and a single destructive
///   confirm that is disabled unless the preview says it can apply
///   (ConversationFileRewindDialog.tsx:127-137, :192-202).
/// - [FileRewindDialogVariant.editConflict] is the edit composer's entry: it lists
///   the unsafe and ignored files only, and offers no apply at all, because the
///   edit cannot go through with files it cannot safely reset. Its two actions are
///   Cancel and "reset chat only and send"
///   (ConversationFileRewindDialog.tsx:138-157, :172-191).
///
/// Both variants carry the same three states the reference draws: loading,
/// no preview, and an error line under the list.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart'
    show FileRewindFile, FileRewindPreview, FileRewindRefused;

import '../l10n/app_localization.dart';
import 'file_rewind.dart';

enum FileRewindDialogVariant { fileRewind, editConflict }

/// How the dialog closed.
enum FileRewindDialogResult { applied, conversationOnly, dismissed }

class FileRewindDialog extends StatelessWidget {
  const FileRewindDialog({
    super.key,
    required this.variant,
    this.preview,
    this.loading = false,
    this.applying = false,
    this.error,
    this.onApply,
    this.onConversationOnly,
  });

  final FileRewindDialogVariant variant;
  final FileRewindPreview? preview;
  final bool loading;
  final bool applying;
  final String? error;
  final VoidCallback? onApply;
  final VoidCallback? onConversationOnly;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    final p = preview;
    final safe = p?.safeFiles ?? const <FileRewindFile>[];
    final unsafe = p?.unsafeFiles ?? const <FileRewindFile>[];
    final ignored = p?.ignoredFiles ?? const <FileRewindFile>[];

    return AlertDialog(
      key: const Key('file-rewind-dialog'),
      backgroundColor: colors.menu,
      title: Text(
        variant == FileRewindDialogVariant.editConflict
            ? r.chatEditWorkspaceConflictTitle
            : r.chatChangeSummaryRewindDialogTitle,
        style: context.typography.lg,
      ),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                variant == FileRewindDialogVariant.editConflict
                    ? r.chatEditWorkspaceConflictDescription
                    : r.chatChangeSummaryRewindDialogDescription,
                style: context.typography.base
                    .copyWith(color: colors.foregroundSubtle),
              ),
              const SizedBox(height: 12),
              if (loading)
                Row(children: [
                  const SizedBox(
                      width: 14,
                      height: 14,
                      child: CircularProgressIndicator(strokeWidth: 2)),
                  const SizedBox(width: 8),
                  Text(r.chatChangeSummaryRewindDialogLoading),
                ])
              else if (p != null) ...[
                if (variant == FileRewindDialogVariant.fileRewind)
                  _section(context,
                      title: r.chatChangeSummaryRewindDialogSafeTitle(safe.length),
                      files: safe,
                      showReason: false),
                _section(context,
                    title:
                        r.chatChangeSummaryRewindDialogUnsafeTitle(unsafe.length),
                    files: unsafe,
                    showReason: true),
                if (ignored.isNotEmpty)
                  _section(context,
                      title: r
                          .chatChangeSummaryRewindDialogIgnoredTitle(ignored.length),
                      files: ignored,
                      showReason: true),
                if (variant == FileRewindDialogVariant.fileRewind && !p.canApply)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Text(
                      r.chatChangeSummaryRewindDialogCannotApply,
                      key: const Key('file-rewind-cannot-apply'),
                      style: context.typography.base
                          .copyWith(color: colors.foregroundSubtle),
                    ),
                  ),
              ] else
                Text(
                  r.chatChangeSummaryRewindDialogNoPreview,
                  style: context.typography.base
                      .copyWith(color: colors.foregroundSubtle),
                ),
              if (error != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(
                    error!,
                    key: const Key('file-rewind-error'),
                    style:
                        context.typography.base.copyWith(color: colors.destructive),
                  ),
                ),
            ],
          ),
        ),
      ),
      actions: variant == FileRewindDialogVariant.editConflict
          ? [
              TextButton(
                key: const Key('file-rewind-cancel'),
                onPressed: applying ? null : () => Navigator.of(context).pop(),
                child: Text(r.commonCancel),
              ),
              FilledButton(
                key: const Key('file-rewind-conversation-only'),
                onPressed: applying || loading ? null : onConversationOnly,
                child: Text(r.chatEditWorkspaceConflictConversationOnly),
              ),
            ]
          : [
              FilledButton(
                key: const Key('file-rewind-apply'),
                onPressed: (p?.canApply ?? false) && !applying && !loading
                    ? onApply
                    : null,
                child: Text(r.chatChangeSummaryRewindDialogConfirm),
              ),
            ],
    );
  }

  Widget _section(
    BuildContext context, {
    required String title,
    required List<FileRewindFile> files,
    required bool showReason,
  }) {
    final r = context.r;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(title, style: context.typography.base),
          for (final f in files)
            Container(
              key: Key('file-rewind-file-${f.path}'),
              margin: const EdgeInsets.only(top: 4),
              padding:
                  const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              decoration: BoxDecoration(
                color: colors.input.withValues(alpha: 0.3),
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: colors.border),
              ),
              child: Row(children: [
                Expanded(
                  child: Text(
                    f.path,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.base,
                  ),
                ),
                const SizedBox(width: 12),
                Text(
                  showReason
                      ? fileRewindReasonText(r, f.reason)
                      : r.chatChangeSummaryRewindDialogOperationCount(
                          f.operationCount),
                  style: context.typography.base
                      .copyWith(color: colors.foregroundSubtle),
                ),
              ]),
            ),
        ],
      ),
    );
  }
}

/// Opens the dialog and answers how it closed.
///
/// [preview] runs once the dialog is on screen, the way the reference does it
/// (v4/ConversationFileSummaryPanel.tsx:184-196): the check is visible while it
/// runs instead of the button seeming to do nothing. Pass [known] when the
/// preview is already in hand, as the edit composer has it: there the dialog only
/// opens once the host has said the files cannot be safely reset
/// (v4/ConversationRowView.tsx:1104-1111).
Future<FileRewindDialogResult> showFileRewindDialog({
  required BuildContext context,
  required FileRewindDialogVariant variant,
  Future<FileRewindPreview> Function()? preview,
  Future<bool> Function()? apply,
  FileRewindPreview? known,
}) async {
  final r = context.r;
  final result = await showDialog<FileRewindDialogResult>(
    context: context,
    barrierDismissible: true,
    builder: (dialogCtx) {
      FileRewindPreview? shown = known;
      var loading = known == null;
      var applying = false;
      String? error;
      return StatefulBuilder(builder: (ctx, setState) {
        Future<void> load() async {
          if (known != null || preview == null) return;
          try {
            final p = await preview();
            if (!ctx.mounted) return;
            setState(() {
              shown = p;
              loading = false;
            });
          } on FileRewindRefused catch (e) {
            if (!ctx.mounted) return;
            setState(() {
              loading = false;
              error = fileRewindRefusalText(r, e.refusal);
            });
          } catch (_) {
            if (!ctx.mounted) return;
            setState(() {
              loading = false;
              error = r.chatChangeSummaryRewindDialogError;
            });
          }
        }

        if (loading && preview != null) {
          // First frame only: StatefulBuilder rebuilds would otherwise re-run it.
          WidgetsBinding.instance.addPostFrameCallback((_) => load());
        }

        Future<void> runApply() async {
          if (apply == null || applying) return;
          setState(() {
            applying = true;
            error = null;
          });
          try {
            final ok = await apply();
            if (!ctx.mounted) return;
            if (ok) {
              Navigator.of(ctx).pop(FileRewindDialogResult.applied);
            } else {
              setState(() {
                applying = false;
                error = r.chatChangeSummaryRewindDialogError;
              });
            }
          } catch (_) {
            if (!ctx.mounted) return;
            setState(() {
              applying = false;
              error = r.chatChangeSummaryRewindDialogError;
            });
          }
        }

        return FileRewindDialog(
          variant: variant,
          preview: shown,
          loading: loading,
          applying: applying,
          error: error,
          onApply: () => runApply(),
          onConversationOnly: () =>
              Navigator.of(ctx).pop(FileRewindDialogResult.conversationOnly),
        );
      });
    },
  );
  return result ?? FileRewindDialogResult.dismissed;
}
