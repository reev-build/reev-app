/// MessageChangeSummaryPanel, ported from the original
/// ui/src/MessageChangeSummaryPanel.tsx: collapsible "N files changed +A -B"
/// card with a per-file list (name, per-file counts, Review action) and the
/// turn's rewind entry. The entry opens the read-only preview and never rewinds
/// on the tap: the dialog's confirm is the only thing that applies
/// (v4/ConversationFileSummaryPanel.tsx:184-214). Mobile follows the original's
/// compactForRemoteControl behavior: the desktop "open with" split menu is
/// hidden, the row tap opens the in-app diff preview.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import 'bidi.dart';
import 'min_hit_target.dart';

/// One changed file (original ZCodeTaskChangeSummary.files[]).
class ChangeSummaryFile {
  const ChangeSummaryFile(
      {required this.path,
      this.added = 0,
      this.removed = 0,
      this.hasDiff = false});
  final String path;
  final int added;
  final int removed;

  /// Whether a diff preview exists for this file (original: diffViewerSource
  /// != null, i.e. a persisted snapshot or readonly patch for this path).
  final bool hasDiff;
}

/// Original ZCodeTaskChangeSummary. The host passes the per-turn recompute
/// result when it has changeDetails (original: buildTurnChangeSummary(
/// changeDetails) ?? summary; taskChangeSummary.js is not in the drop, so
/// the recompute stays host-side).
class PaneChangeSummary {
  const PaneChangeSummary({
    required this.files,
    this.fileState = 'applied',
  });
  final List<ChangeSummaryFile> files;

  /// 'applied' | 'reverted' (original ZCodeTurnFileState).
  final String fileState;

  int get fileCount => files.length;
  int get added => files.fold(0, (a, f) => a + f.added);
  int get removed => files.fold(0, (a, f) => a + f.removed);
  bool get isRewindApplied => fileState == 'reverted';
}

class MessageChangeSummaryPanel extends StatefulWidget {
  const MessageChangeSummaryPanel({
    super.key,
    required this.summary,
    this.onRewind,
    this.rewindBusy = false,
    this.onOpenDiff,
  });

  final PaneChangeSummary summary;

  /// Opens the rewind preview for this turn's files. Null hides the entry, which
  /// is what a session with no preview capability and a read-only session do.
  ///
  /// It is a preview, not the rewind: the reference's panel button calls the
  /// read-only query and opens the dialog
  /// (v4/ConversationFileSummaryPanel.tsx:184-196), and only the dialog's confirm
  /// applies (:199-214).
  final VoidCallback? onRewind;

  /// A preview or an apply is in flight for this turn.
  final bool rewindBusy;

  /// Original onOpenCodeViewer for the per-file diff. Null: rows inert.
  final void Function(String path)? onOpenDiff;

  @override
  State<MessageChangeSummaryPanel> createState() =>
      _MessageChangeSummaryPanelState();
}

class _MessageChangeSummaryPanelState extends State<MessageChangeSummaryPanel> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final summary = widget.summary;
    final filesChangedLabel = s.tf(
        summary.fileCount == 1 ? 'csFilesOne' : 'csFilesOther',
        {'count': '${summary.fileCount}'});
    final toggleLabel =
        s.t(summary.isRewindApplied ? 'csReverted' : 'csRewind');
    final panelToggleLabel = s.t(_open ? 'csCollapse' : 'csExpand');
    final canRewind = widget.onRewind != null &&
        summary.fileCount > 0 &&
        !summary.isRewindApplied;

    return Container(
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: colors.border),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: 44, // 44px hit area (user rule); original h-10
            child: Row(
              children: [
                Expanded(
                  child: GestureDetector(
                    key: const Key('cs-toggle'),
                    behavior: HitTestBehavior.opaque,
                    // Semantics announce expand/collapse.
                    excludeFromSemantics: true,
                    onTap: () => setState(() => _open = !_open),
                    child: Semantics(
                      button: true,
                      label: panelToggleLabel,
                      child: Row(
                        children: [
                          const SizedBox(width: 8),
                          AnimatedRotation(
                            turns: _open ? 0.25 : 0,
                            duration:
                                context.motion.effective(context.motion.fast),
                            child: Icon(Icons.chevron_right,
                                size: 14, color: colors.foregroundSubtlest),
                          ),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Text(
                              filesChangedLabel,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(
                                  fontSize: 13,
                                  fontWeight: FontWeight.w500,
                                  color: colors.foreground),
                            ),
                          ),
                          // Signed counts are LTR islands: in RTL the sign must
                          // not trail the digits.
                          LtrIsland(
                            child: Text.rich(
                              TextSpan(children: [
                                TextSpan(
                                    text: '+${summary.added} ',
                                    style: TextStyle(color: colors.diffAdded)),
                                TextSpan(
                                    text: '-${summary.removed}',
                                    style:
                                        TextStyle(color: colors.diffRemoved)),
                              ]),
                              style: const TextStyle(
                                  fontSize: 13,
                                  fontFeatures: [FontFeature.tabularFigures()]),
                            ),
                          ),
                          const SizedBox(width: 8),
                        ],
                      ),
                    ),
                  ),
                ),
                if (widget.onRewind != null && summary.fileCount > 0)
                  Padding(
                    padding: const EdgeInsetsDirectional.only(end: 6),
                    child: MinHitTarget(
                      child: TextButton.icon(
                        key: const Key('cs-rewind'),
                        onPressed: canRewind && !widget.rewindBusy
                            ? widget.onRewind
                            : null,
                        icon: widget.rewindBusy
                            ? const SizedBox(
                                width: 14,
                                height: 14,
                                child:
                                    CircularProgressIndicator(strokeWidth: 2))
                            : const Icon(Icons.undo, size: 14),
                        label: Text(toggleLabel),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          // Original CollapsibleContent: collapsed rows are truly absent.
          if (_open)
            Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                for (final file in summary.files)
                  _fileRow(context, file, s.t('csReview')),
              ],
            ),
        ],
      ),
    );
  }

  Widget _fileRow(
      BuildContext context, ChangeSummaryFile file, String reviewLabel) {
    final colors = context.colors;
    final canOpen = file.hasDiff && widget.onOpenDiff != null;
    final name = file.path.split('/').last;
    final dir = file.path.length > name.length
        ? file.path.substring(0, file.path.length - name.length)
        : '';
    return InkWell(
      key: Key('cs-file-${file.path}'),
      onTap: canOpen ? () => widget.onOpenDiff!(file.path) : null,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
        child: Row(
          children: [
            Expanded(
              child: Row(
                children: [
                  Flexible(
                    child: Text.rich(
                      TextSpan(children: [
                        TextSpan(
                          text: name,
                          style: TextStyle(
                              fontSize: 13,
                              fontWeight: FontWeight.w500,
                              color: colors.foreground),
                        ),
                        if (dir.isNotEmpty)
                          TextSpan(
                            text: ' $dir',
                            style: TextStyle(
                                fontSize: 13, color: colors.foregroundSubtlest),
                          ),
                      ]),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: 8),
                  LtrIsland(
                    child: Text.rich(
                      TextSpan(children: [
                        if (file.added > 0)
                          TextSpan(
                              text: '+${file.added} ',
                              style: TextStyle(color: colors.diffAdded)),
                        if (file.removed > 0)
                          TextSpan(
                              text: '-${file.removed}',
                              style: TextStyle(color: colors.diffRemoved)),
                      ]),
                      style: const TextStyle(
                          fontSize: 13,
                          fontFeatures: [FontFeature.tabularFigures()]),
                    ),
                  ),
                ],
              ),
            ),
            MinHitTarget(
              child: TextButton(
                key: Key('cs-review-${file.path}'),
                onPressed: canOpen ? () => widget.onOpenDiff!(file.path) : null,
                child: Text(reviewLabel),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
