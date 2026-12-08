import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import '../display.dart';
import '../models.dart';
import '../review_notes.dart';
import '../strings.dart';
import 'common.dart';
import 'review_notes_sheet.dart';

/// Localized "N lines omitted" / "N unmodified lines" for the diff viewer.
ReevDiffLabels gitDiffLabels(GitStrings s) => ReevDiffLabels(
  truncatedLines: s.omittedLines,
  unmodifiedLines: s.unmodifiedLines,
  lineA11y: (kind, content) => switch (kind) {
    DiffLineKind.added => s.t('git.diff.a11y.added', {'line': content}),
    DiffLineKind.removed => s.t('git.diff.a11y.removed', {'line': content}),
    _ => content,
  },
);

/// What the expanded card shows for a file (loading / diff / fallback).
/// Patches longer than this many characters use the virtualized view.
const int largePatchChars = 40000;

/// Virtualized unified-diff lines for very large patches: fixed 20px rows in
/// a bounded, scrollable box so only the visible lines are built.
class GitLargePatch extends StatefulWidget {
  const GitLargePatch({
    super.key,
    required this.patch,
    required this.strings,
    this.notes,
    this.path,
    this.scrollController,
    this.fontSize,
  });
  final String patch;
  final GitStrings strings;

  /// Review-note sketch: when set, long-pressing a line also offers
  /// "Add note" next to copy.
  final GitReviewNotesController? notes;
  final String? path;

  /// Optional controller so hosts can jump to a line (itemExtent rows).
  final ScrollController? scrollController;

  /// Appearance > Code size for these rows; null keeps the typography's own
  /// size and the fixed 20 px row.
  final double? fontSize;

  static const double rowHeight = 20;

  @override
  State<GitLargePatch> createState() => _GitLargePatchState();
}

class _GitLargePatchState extends State<GitLargePatch> {
  /// Rows follow the code size the way the code viewer's rows do, and keep the
  /// 20 px pitch they have always had until the glyph needs more, so a size
  /// change never clips a descender.
  double get _rowHeight {
    if (widget.fontSize == null) return GitLargePatch.rowHeight;
    final needed = widget.fontSize! * 1.45;
    return needed < GitLargePatch.rowHeight ? GitLargePatch.rowHeight : needed;
  }

  @override
  Widget build(BuildContext context) {
    final strings = widget.strings;
    final patch = widget.patch;
    final notes = widget.notes;
    final colors = context.colors;
    final t = context.typography;
    final lines = patch.split('\n');
    final maxH = MediaQuery.sizeOf(context).height * 0.7;
    final h = (lines.length * _rowHeight)
        .clamp(_rowHeight, maxH)
        .toDouble();
    return Semantics(
      container: true,
      label: strings.t('git.diff.largePatch', {
        'n': strings.number(lines.length),
      }),
      child: SizedBox(
        height: h,
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: ListView.builder(
            controller: widget.scrollController,
            itemCount: lines.length,
            itemExtent: _rowHeight,
            itemBuilder: (context, i) {
              final l = lines[i];
              final added = l.startsWith('+') && !l.startsWith('+++');
              final removed = l.startsWith('-') && !l.startsWith('---');
              final hunk = l.startsWith('@@');
              return Container(
                height: _rowHeight,
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s2,
                ),
                alignment: AlignmentDirectional.centerStart,
                color: added
                    ? colors.diffAddedLine()
                    : removed
                    ? colors.diffRemovedLine()
                    : null,
                child: Semantics(
                  label: added
                      ? strings.t('git.diff.a11y.added', {'line': l})
                      : removed
                      ? strings.t('git.diff.a11y.removed', {'line': l})
                      : l,
                  excludeSemantics: true,
                  child: GitCopyable(
                  text: l,
                  onAddNote: notes == null
                      ? null
                      : () => showGitReviewNoteSheet(
                          context,
                          notes: notes,
                          path: widget.path ?? '',
                          lineNumber: i + 1,
                          lineContent: l,
                        ),
                  child: Text(
                    l,
                    maxLines: 1,
                    softWrap: false,
                    overflow: TextOverflow.clip,
                      style: t.monoBase.copyWith(
                        fontSize: widget.fontSize,
                        color: added
                            ? colors.diffAddedText()
                            : removed
                            ? colors.diffRemovedText()
                            : hunk
                            ? colors.foregroundSubtle
                            : colors.foreground,
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}

class GitDiffBody extends StatefulWidget {
  const GitDiffBody({
    super.key,
    required this.diff,
    required this.loading,
    required this.strings,
    this.notes,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.fontSize,
    this.spanBuilder,
  });
  final GitDiffResult? diff;
  final bool loading;
  final GitStrings strings;

  /// Review-note sketch: when set, long-pressing a diff line also offers
  /// "Add note" next to copy, and a notes entry row appears above the diff.
  final GitReviewNotesController? notes;

  /// Appearance > Code switches, passed through to the viewer. The defaults
  /// are the viewer's own, so a host that does not know the setting renders
  /// exactly what it rendered before.
  final bool showLineNumbers;
  final bool wrapLongLines;

  /// Appearance > Code theme: the syntax span builder for both renderers. Null
  /// renders plain text, which is what every host did before the theme selects
  /// were wired.
  final ReevDiffSpanBuilder? spanBuilder;

  /// Appearance > Code size. Null keeps each renderer's own default (12 px for
  /// the diff viewers, the typography's mono size for the large-patch
  /// fallback), which is what a host that does not know the setting renders.
  final double? fontSize;

  @override
  State<GitDiffBody> createState() => _GitDiffBodyState();
}

class _GitDiffBodyState extends State<GitDiffBody> {
  final _largePatchScroll = ScrollController();

  @override
  void dispose() {
    _largePatchScroll.dispose();
    super.dispose();
  }

  void _jumpToLine(int line) {
    if (!_largePatchScroll.hasClients) return;
    final needed = (widget.fontSize ?? 12) * 1.45;
    final rowHeight = needed < GitLargePatch.rowHeight
        ? GitLargePatch.rowHeight
        : needed;
    final target =
        (line - 1) * rowHeight - MediaQuery.sizeOf(context).height * 0.3;
    _largePatchScroll.animateTo(
      target.clamp(0.0, _largePatchScroll.position.maxScrollExtent),
      duration: context.motion.fast,
      curve: context.motion.curve,
    );
  }

  Widget _notesEntry(BuildContext context, String path) {
    final notes = widget.notes!;
    final strings = widget.strings;
    return ListenableBuilder(
      listenable: notes,
      builder: (ctx, _) {
        final count = notes.forPath(path).length;
        if (count == 0) return const SizedBox.shrink();
        return Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(
            ReevSpacing.s2,
            ReevSpacing.s1,
            ReevSpacing.s2,
            0,
          ),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: ReevButton(
              label: strings.reviewNotes(count),
              variant: ReevButtonVariant.secondary,
              icon: const Icon(Icons.sticky_note_2_outlined),
              onPressed: () => showGitReviewNotesSheet(
                ctx,
                notes: notes,
                path: path,
                onJump: _jumpToLine,
              ),
            ),
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final diff = widget.diff;
    final loading = widget.loading;
    final strings = widget.strings;
    final colors = context.colors;
    final t = context.typography;
    if (loading) {
      return Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          vertical: ReevSpacing.s4,
        ),
        child: Center(
          child: Text(
            strings.t('common.loading'),
            style: t.base.copyWith(color: colors.foregroundSubtle),
          ),
        ),
      );
    }
    final d = diff;
    if (d != null &&
        d.availability == GitDiffAvailability.patch &&
        d.patch != null &&
        d.patch!.isNotEmpty) {
      if (d.patch!.length > largePatchChars) {
        final body = GitLargePatch(
          patch: d.patch!,
          strings: strings,
          notes: widget.notes,
          path: d.path,
          scrollController: _largePatchScroll,
          fontSize: widget.fontSize,
        );
        if (widget.notes == null) return body;
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [_notesEntry(context, d.path), Flexible(child: body)],
        );
      }
      final viewer = ReevDiffViewer.patch(
        patch: d.patch!,
        labels: gitDiffLabels(strings),
        shrinkWrap: true,
        showLineNumbers: widget.showLineNumbers,
        wrapLongLines: widget.wrapLongLines,
        fontSize: widget.fontSize ?? 12,
        spanBuilder: widget.spanBuilder,
        onRowLongPress: (ctx, item, pos) => showGitLineMenu(
          ctx,
          globalPosition: pos,
          copyText: item.content,
          onAddNote: widget.notes == null
              ? null
              : () => showGitReviewNoteSheet(
                  ctx,
                  notes: widget.notes!,
                  path: d.path,
                  lineNumber: item.number,
                  lineContent: item.content,
                ),
        ),
      );
      if (widget.notes == null) return viewer;
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [_notesEntry(context, d.path), viewer],
      );
    }
    if (d != null &&
        d.availability == GitDiffAvailability.patch &&
        d.beforeContent != null &&
        d.afterContent != null) {
      final viewer = ReevDiffViewer.contents(
        before: d.beforeContent!,
        after: d.afterContent!,
        path: d.path,
        labels: gitDiffLabels(strings),
        shrinkWrap: true,
        showLineNumbers: widget.showLineNumbers,
        wrapLongLines: widget.wrapLongLines,
        fontSize: widget.fontSize ?? 12,
        spanBuilder: widget.spanBuilder,
        onRowLongPress: (ctx, item, pos) => showGitLineMenu(
          ctx,
          globalPosition: pos,
          copyText: item.content,
          onAddNote: widget.notes == null
              ? null
              : () => showGitReviewNoteSheet(
                  ctx,
                  notes: widget.notes!,
                  path: d.path,
                  lineNumber: item.number,
                  lineContent: item.content,
                ),
        ),
      );
      if (widget.notes == null) return viewer;
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [_notesEntry(context, d.path), viewer],
      );
    }
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 16,
        vertical: 12,
      ),
      child: Text(
        strings.t(
          gitDiffFallbackMessageId(
            d?.availability ?? GitDiffAvailability.unavailable,
          ),
        ),
        style: t.base.copyWith(color: colors.foregroundSubtle),
      ),
    );
  }
}
