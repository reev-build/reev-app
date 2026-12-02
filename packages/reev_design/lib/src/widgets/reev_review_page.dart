import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_code_colors.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_badge.dart';
import 'reev_button.dart';
import 'reev_dialog.dart';
import 'reev_feedback.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import 'reev_panda.dart';
import 'reev_sheet.dart';
import 'reev_states.dart';
import 'reev_text_field.dart';

/// Review screen (design only): the turn's changed files with per-path
/// Apply / Discard and a hunk view, secrets findings that block Commit, the
/// commit and PR actions, and the CI badge. The shell maps the review RPCs to
/// these types; every string and number is formatted by the caller
/// (ScreensL10n, numbers as the catalog formats them) and arrives ready to
/// show. Code, paths, URLs and log text are always pinned LTR.

enum ReevFileKind { added, modified, deleted, renamed, binary }

/// What the user decided for one path.
enum ReevFileDecision { pending, applied, discarded }

enum ReevDiffLineKind { context, added, removed }

class ReevDiffLine {
  const ReevDiffLine(this.kind, this.text, {this.oldNo, this.newNo});
  final ReevDiffLineKind kind;
  final String text;
  final int? oldNo;
  final int? newNo;
}

/// One hunk. Build it from the backend's unified patch text with
/// [ReevDiffHunk.parse] or pass [lines] directly.
class ReevDiffHunk {
  const ReevDiffHunk({required this.header, required this.lines});

  /// "@@ -3,4 +3,6 @@ ..." shown muted above the lines.
  final String header;
  final List<ReevDiffLine> lines;

  /// Parses a single-hunk unified patch ("@@ -a,b +c,d @@" then " ", "+",
  /// "-" prefixed lines). Lines with other prefixes ("\ No newline") are
  /// skipped. Line numbers come from the header.
  factory ReevDiffHunk.parse(String patch) {
    final rows = patch.split('\n');
    var header = '';
    var o = 0;
    var n = 0;
    final lines = <ReevDiffLine>[];
    final re = RegExp(r'^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@');
    for (final r in rows) {
      if (r.startsWith('@@')) {
        header = r;
        final m = re.firstMatch(r);
        if (m != null) {
          o = int.parse(m.group(1)!);
          n = int.parse(m.group(2)!);
        }
      } else if (r.startsWith('+')) {
        lines.add(
          ReevDiffLine(ReevDiffLineKind.added, r.substring(1), newNo: n++),
        );
      } else if (r.startsWith('-')) {
        lines.add(
          ReevDiffLine(ReevDiffLineKind.removed, r.substring(1), oldNo: o++),
        );
      } else if (r.startsWith(' ')) {
        lines.add(
          ReevDiffLine(
            ReevDiffLineKind.context,
            r.substring(1),
            oldNo: o++,
            newNo: n++,
          ),
        );
      }
    }
    return ReevDiffHunk(header: header, lines: lines);
  }
}

class ReevReviewFile {
  const ReevReviewFile({
    required this.path,
    required this.kind,
    required this.addedLabel,
    required this.removedLabel,
    this.oldPath,
    this.hunks = const [],
    this.decision = ReevFileDecision.pending,
    this.busy = false,
  });

  /// Repo-relative path, shown LTR.
  final String path;
  final ReevFileKind kind;

  /// Pre-formatted "+12" / "−3" (caller formats; empty hides the count).
  final String addedLabel;
  final String removedLabel;

  /// Previous path for [ReevFileKind.renamed].
  final String? oldPath;
  final List<ReevDiffHunk> hunks;
  final ReevFileDecision decision;

  /// An apply / discard RPC for this path is in flight.
  final bool busy;
}

class ReevSecretFinding {
  const ReevSecretFinding({
    required this.path,
    required this.lineLabel,
    required this.kind,
  });
  final String path;

  /// Pre-formatted line ("12" or "L12").
  final String lineLabel;

  /// Finding kind as the backend names it (e.g. "aws-access-key"), LTR.
  final String kind;
}

enum ReevCiState { none, pending, passing, failing }

class ReevCiStatus {
  const ReevCiStatus({
    this.state = ReevCiState.none,
    this.checkName,
    this.failedLogTail,
  });
  final ReevCiState state;
  final String? checkName;
  final String? failedLogTail;
}

class ReevPrResult {
  const ReevPrResult({required this.numberLabel, required this.url});

  /// "#42", pre-formatted.
  final String numberLabel;
  final String url;
}

enum ReevRestoreKind { edited, deleted, created }

class ReevRestoreItem {
  const ReevRestoreItem(this.path, this.kind);
  final String path;
  final ReevRestoreKind kind;
}

class ReevReviewLabels {
  const ReevReviewLabels({
    required this.title,
    required this.filesTitle,
    required this.summary,
    required this.kindAdded,
    required this.kindModified,
    required this.kindDeleted,
    required this.kindRenamed,
    required this.kindBinary,
    required this.applyLabel,
    required this.discardLabel,
    required this.decisionApplied,
    required this.decisionDiscarded,
    required this.discardConfirmTitle,
    required this.discardConfirmBody,
    required this.discardConfirmAction,
    required this.cancelLabel,
    required this.expandLabel,
    required this.collapseLabel,
    required this.binaryNote,
    required this.noHunksNote,
    required this.lineAddedLabel,
    required this.lineRemovedLabel,
    required this.secretsTitle,
    required this.secretsBody,
    required this.secretLine,
    required this.commitLabel,
    required this.commitBlockedNote,
    required this.createPrLabel,
    required this.prCreated,
    required this.openPrLabel,
    required this.ciNone,
    required this.ciPending,
    required this.ciPassing,
    required this.ciFailing,
    required this.ciLogTitle,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.offlineLabel,
    required this.progressLabel,
  });
  final String title;
  final String filesTitle;

  /// "3 files changed" (caller pluralizes and formats).
  final String summary;
  final String kindAdded;
  final String kindModified;
  final String kindDeleted;
  final String kindRenamed;
  final String kindBinary;
  final String applyLabel;

  /// Existing key gitActionDiscard.
  final String discardLabel;
  final String decisionApplied;
  final String decisionDiscarded;
  final String discardConfirmTitle;
  final String Function(String path) discardConfirmBody;
  final String discardConfirmAction;
  final String cancelLabel;
  final String expandLabel;
  final String collapseLabel;
  final String binaryNote;
  final String noHunksNote;

  /// Spoken prefix for diff lines, so +/- is not color-only.
  final String lineAddedLabel;
  final String lineRemovedLabel;
  final String secretsTitle;
  final String secretsBody;

  /// "{path}, line {n}" is built by the caller per finding.
  final String Function(String lineLabel) secretLine;

  /// Existing key gitActionCommit.
  final String commitLabel;

  /// Shown under a disabled Commit while secrets are present.
  final String commitBlockedNote;
  final String createPrLabel;
  final String prCreated;
  final String openPrLabel;
  final String ciNone;
  final String ciPending;
  final String ciPassing;
  final String ciFailing;
  final String ciLogTitle;
  final String emptyTitle;
  final String errorTitle;

  /// Existing key screensRetry.
  final String retryLabel;
  final String offlineLabel;
  final String progressLabel;
}

(ReevBadgeStatus, String) _kindBadge(ReevFileKind k, ReevReviewLabels l) =>
    switch (k) {
      ReevFileKind.added => (ReevBadgeStatus.success, l.kindAdded),
      ReevFileKind.modified => (ReevBadgeStatus.progress, l.kindModified),
      ReevFileKind.deleted => (ReevBadgeStatus.destructive, l.kindDeleted),
      ReevFileKind.renamed => (ReevBadgeStatus.warning, l.kindRenamed),
      ReevFileKind.binary => (ReevBadgeStatus.idle, l.kindBinary),
    };

Color _muted(BuildContext context) {
  final c = context.colors;
  return reevLegibleText(c.foregroundSubtle, c.background, c.foreground);
}

/// A path pinned LTR, directory muted and file name emphasized, aligned to
/// the reading-start edge so it sits with the rest of an RTL layout.
class ReevPathText extends StatelessWidget {
  const ReevPathText(this.path, {super.key});
  final String path;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final i = path.lastIndexOf('/');
    final dir = i < 0 ? '' : path.substring(0, i + 1);
    final base = i < 0 ? path : path.substring(i + 1);
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Text.rich(
        TextSpan(
          children: [
            TextSpan(
              text: dir,
              style: TextStyle(color: _muted(context)),
            ),
            TextSpan(
              text: base,
              style: TextStyle(
                color: colors.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
        textDirection: TextDirection.ltr,
        style: type.monoBase,
      ),
    );
  }
}

/// Unified-diff hunk. Always LTR (code), scrolls horizontally, tinted lines
/// plus a +/- mark so meaning never rests on color alone.
class ReevDiffHunkView extends StatelessWidget {
  const ReevDiffHunkView({
    super.key,
    required this.hunk,
    required this.addedLabel,
    required this.removedLabel,
  });
  final ReevDiffHunk hunk;
  final String addedLabel;
  final String removedLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final mono = type.monoBase.copyWith(
      fontSize: type.caption.fontSize,
      height: 1.45,
    );
    Widget line(ReevDiffLine l) {
      final (bg, fg, mark, spoken) = switch (l.kind) {
        ReevDiffLineKind.added => (
          colors.diffAddedLine(),
          colors.diffAddedText(),
          '+',
          addedLabel,
        ),
        ReevDiffLineKind.removed => (
          colors.diffRemovedLine(),
          colors.diffRemovedText(),
          '-',
          removedLabel,
        ),
        ReevDiffLineKind.context => (
          const Color(0x00000000),
          colors.foreground,
          ' ',
          '',
        ),
      };
      final no = l.newNo ?? l.oldNo;
      return Semantics(
        label: spoken.isEmpty ? l.text : '$spoken: ${l.text}',
        excludeSemantics: true,
        child: ColoredBox(
          color: bg,
          child: Row(
            children: [
              SizedBox(
                width: 40,
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(
                    end: ReevSpacing.s2,
                  ),
                  child: Text(
                    no == null ? '' : '$no',
                    textAlign: TextAlign.end,
                    style: mono.copyWith(color: _muted(context)),
                  ),
                ),
              ),
              SizedBox(
                width: 14,
                child: Text(mark, style: mono.copyWith(color: fg)),
              ),
              Text(l.text, style: mono.copyWith(color: fg)),
              const SizedBox(width: ReevSpacing.s3),
            ],
          ),
        ),
      );
    }

    return Directionality(
      textDirection: TextDirection.ltr,
      child: ClipRRect(
        borderRadius: context.shape.lgRadius,
        child: ColoredBox(
          color: colors.background,
          child: LayoutBuilder(
            builder: (context, c) => SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: ConstrainedBox(
                constraints: BoxConstraints(minWidth: c.maxWidth),
                child: IntrinsicWidth(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (hunk.header.isNotEmpty)
                        Padding(
                          padding: const EdgeInsetsDirectional.symmetric(
                            horizontal: ReevSpacing.s2,
                            vertical: ReevSpacing.s1,
                          ),
                          child: Text(
                            hunk.header,
                            style: mono.copyWith(color: _muted(context)),
                          ),
                        ),
                      for (final l in hunk.lines) line(l),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// CI badge with the failing check's name and a selectable log tail.
class ReevCiPanel extends StatelessWidget {
  const ReevCiPanel({super.key, required this.ci, required this.labels});
  final ReevCiStatus ci;
  final ReevReviewLabels labels;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final (status, label) = switch (ci.state) {
      ReevCiState.none => (ReevBadgeStatus.idle, labels.ciNone),
      ReevCiState.pending => (ReevBadgeStatus.progress, labels.ciPending),
      ReevCiState.passing => (ReevBadgeStatus.success, labels.ciPassing),
      ReevCiState.failing => (ReevBadgeStatus.destructive, labels.ciFailing),
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Wrap(
          spacing: ReevSpacing.s2,
          runSpacing: ReevSpacing.s1,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            ReevBadge(status: status, label: label),
            if (ci.checkName != null)
              Text(
                ci.checkName!,
                textDirection: TextDirection.ltr,
                style: type.monoBase.copyWith(
                  color: _muted(context),
                  fontSize: type.caption.fontSize,
                ),
              ),
          ],
        ),
        if (ci.state == ReevCiState.failing && ci.failedLogTail != null) ...[
          const SizedBox(height: ReevSpacing.s2),
          Text(
            labels.ciLogTitle,
            style: type.caption.copyWith(color: _muted(context)),
          ),
          const SizedBox(height: ReevSpacing.s1),
          Directionality(
            textDirection: TextDirection.ltr,
            child: Container(
              width: double.infinity,
              padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
              decoration: BoxDecoration(
                color: colors.background,
                borderRadius: context.shape.lgRadius,
                border: Border.all(color: colors.border),
              ),
              child: SelectionArea(
                child: Text(
                  ci.failedLogTail!,
                  maxLines: 10,
                  overflow: TextOverflow.ellipsis,
                  style: type.monoBase.copyWith(
                    fontSize: type.caption.fontSize,
                    color: colors.foreground,
                  ),
                ),
              ),
            ),
          ),
        ],
      ],
    );
  }
}

/// One changed file: path, kind badge, counts, Apply / Discard, hunks.
class ReevReviewFileTile extends StatefulWidget {
  const ReevReviewFileTile({
    super.key,
    required this.file,
    required this.labels,
    this.initiallyExpanded = false,
    this.onApply,
    this.onDiscard,
  });
  final ReevReviewFile file;
  final ReevReviewLabels labels;
  final bool initiallyExpanded;
  final VoidCallback? onApply;
  final VoidCallback? onDiscard;

  @override
  State<ReevReviewFileTile> createState() => _ReevReviewFileTileState();
}

class _ReevReviewFileTileState extends State<ReevReviewFileTile> {
  void _toggle() {
    ReevHaptics.fire(ReevHapticKind.light);
    setState(() => _open = !_open);
  }

  late bool _open = widget.initiallyExpanded;

  @override
  Widget build(BuildContext context) {
    final f = widget.file;
    final l = widget.labels;
    final colors = context.colors;
    final type = context.typography;
    final (kindStatus, kindLabel) = _kindBadge(f.kind, l);
    final decided = f.decision != ReevFileDecision.pending;
    final canAct = !decided && !f.busy;
    return ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s2,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            button: true,
            expanded: _open,
            label: '${f.path}, $kindLabel',
            hint: _open ? l.collapseLabel : l.expandLabel,
            excludeSemantics: true,
            // Explicit semantics tap: excludeSemantics drops the InkWell's own.
            onTap: _toggle,
            child: InkWell(
              borderRadius: context.shape.lgRadius,
              onTap: _toggle,
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          if (f.oldPath != null)
                            Text(
                              f.oldPath!,
                              textDirection: TextDirection.ltr,
                              style: type.monoBase.copyWith(
                                color: _muted(context),
                                decoration: TextDecoration.lineThrough,
                              ),
                            ),
                          ReevPathText(f.path),
                        ],
                      ),
                    ),
                    Icon(
                      _open ? Icons.expand_less : Icons.expand_more,
                      color: colors.foregroundSubtle,
                    ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(height: ReevSpacing.s1),
          Wrap(
            spacing: ReevSpacing.s2,
            runSpacing: ReevSpacing.s1,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              ReevBadge(status: kindStatus, label: kindLabel),
              if (f.addedLabel.isNotEmpty)
                Text(
                  f.addedLabel,
                  textDirection: TextDirection.ltr,
                  style: type.monoBase.copyWith(color: colors.diffAddedText()),
                ),
              if (f.removedLabel.isNotEmpty)
                Text(
                  f.removedLabel,
                  textDirection: TextDirection.ltr,
                  style: type.monoBase.copyWith(
                    color: colors.diffRemovedText(),
                  ),
                ),
              if (decided)
                ReevBadge(
                  status: f.decision == ReevFileDecision.applied
                      ? ReevBadgeStatus.success
                      : ReevBadgeStatus.idle,
                  label: f.decision == ReevFileDecision.applied
                      ? l.decisionApplied
                      : l.decisionDiscarded,
                ),
            ],
          ),
          if (!decided) ...[
            const SizedBox(height: ReevSpacing.s1),
            Wrap(
              spacing: ReevSpacing.s2,
              runSpacing: ReevSpacing.s1,
              children: [
                ReevButton(
                  label: l.applyLabel,
                  size: ReevButtonSize.compact,
                  icon: const Icon(Icons.check),
                  onPressed: canAct && widget.onApply != null
                      ? () {
                          ReevHaptics.fire(ReevHapticKind.medium);
                          widget.onApply!();
                        }
                      : null,
                ),
                ReevButton(
                  label: l.discardLabel,
                  variant: ReevButtonVariant.destructive,
                  size: ReevButtonSize.compact,
                  icon: const Icon(Icons.delete_outline),
                  onPressed: canAct && widget.onDiscard != null
                      ? widget.onDiscard
                      : null,
                ),
              ],
            ),
          ],
          ReevAnimatedSize(
            child: !_open
                ? const SizedBox(width: double.infinity)
                : Padding(
                    padding: const EdgeInsetsDirectional.only(
                      top: ReevSpacing.s2,
                    ),
                    child: _body(context),
                  ),
          ),
        ],
      ),
    );
  }

  Widget _body(BuildContext context) {
    final f = widget.file;
    final l = widget.labels;
    final type = context.typography;
    if (f.kind == ReevFileKind.binary) {
      return Text(
        l.binaryNote,
        style: type.sm.copyWith(color: _muted(context)),
      );
    }
    if (f.hunks.isEmpty) {
      return Text(
        l.noHunksNote,
        style: type.sm.copyWith(color: _muted(context)),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final h in f.hunks) ...[
          ReevDiffHunkView(
            hunk: h,
            addedLabel: l.lineAddedLabel,
            removedLabel: l.lineRemovedLabel,
          ),
          const SizedBox(height: ReevSpacing.s2),
        ],
      ],
    );
  }
}

/// Secrets findings: destructive banner plus one row per finding. While this
/// is non-empty the page disables Commit.
class ReevSecretsBanner extends StatelessWidget {
  const ReevSecretsBanner({
    super.key,
    required this.findings,
    required this.labels,
  });
  final List<ReevSecretFinding> findings;
  final ReevReviewLabels labels;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ReevBanner(
          kind: ReevBannerKind.destructive,
          title: labels.secretsTitle,
          message: labels.secretsBody,
        ),
        const SizedBox(height: ReevSpacing.s2),
        for (final s in findings)
          Semantics(
            container: true,
            label: '${s.path}, ${labels.secretLine(s.lineLabel)}, ${s.kind}',
            excludeSemantics: true,
            child: Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
              child: ReevFakeGlass(
                borderRadius: context.shape.lgRadius,
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    ReevPathText(s.path),
                    const SizedBox(height: ReevSpacing.s1),
                    Wrap(
                      spacing: ReevSpacing.s2,
                      runSpacing: ReevSpacing.s1,
                      children: [
                        Text(
                          labels.secretLine(s.lineLabel),
                          style: type.caption.copyWith(color: _muted(context)),
                        ),
                        Text(
                          s.kind,
                          textDirection: TextDirection.ltr,
                          style: type.monoBase.copyWith(
                            color: context.legibleStatus(colors.destructive),
                            fontSize: type.caption.fontSize,
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class ReevReviewPage extends StatelessWidget {
  const ReevReviewPage({
    super.key,
    required this.state,
    required this.labels,
    this.files = const [],
    this.secrets = const [],
    this.ci = const ReevCiStatus(),
    this.pr,
    this.offline = false,
    this.committing = false,
    this.expandedPaths = const {},
    this.onApply,
    this.onDiscard,
    this.onCommit,
    this.onCreatePr,
    this.onOpenPr,
    this.onRetry,
  });
  final ReevViewState state;
  final ReevReviewLabels labels;
  final List<ReevReviewFile> files;
  final List<ReevSecretFinding> secrets;
  final ReevCiStatus ci;

  /// Set after PR creation succeeds.
  final ReevPrResult? pr;
  final bool offline;
  final bool committing;

  /// Paths whose hunks start open.
  final Set<String> expandedPaths;
  final ValueChanged<String>? onApply;

  /// Fires only after the destructive confirm.
  final ValueChanged<String>? onDiscard;
  final VoidCallback? onCommit;
  final VoidCallback? onCreatePr;
  final ValueChanged<String>? onOpenPr;
  final VoidCallback? onRetry;

  Future<void> _discard(BuildContext context, ReevReviewFile f) async {
    final ok = await showReevConfirm(
      context: context,
      title: labels.discardConfirmTitle,
      message: labels.discardConfirmBody(f.path),
      confirmLabel: labels.discardConfirmAction,
      cancelLabel: labels.cancelLabel,
      destructive: true,
    );
    if (ok == true) onDiscard?.call(f.path);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final blocked = secrets.isNotEmpty;
    final canCommit =
        !blocked && !committing && files.isNotEmpty && onCommit != null;
    final content = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          labels.summary,
          style: type.caption.copyWith(color: _muted(context)),
        ),
        const SizedBox(height: ReevSpacing.s2),
        ReevCiPanel(ci: ci, labels: labels),
        if (blocked) ...[
          const SizedBox(height: ReevSpacing.s4),
          ReevSecretsBanner(findings: secrets, labels: labels),
        ],
        const SizedBox(height: ReevSpacing.s4),
        Text(
          labels.filesTitle,
          style: type.caption.copyWith(color: _muted(context)),
        ),
        const SizedBox(height: ReevSpacing.s2),
        for (final f in files) ...[
          ReevReviewFileTile(
            key: ValueKey(f.path),
            file: f,
            labels: labels,
            initiallyExpanded: expandedPaths.contains(f.path),
            onApply: onApply == null ? null : () => onApply!(f.path),
            onDiscard: onDiscard == null ? null : () => _discard(context, f),
          ),
          const SizedBox(height: ReevSpacing.s2),
        ],
        const SizedBox(height: ReevSpacing.s2),
        if (committing) ...[
          ReevProgress(semanticLabel: labels.progressLabel),
          const SizedBox(height: ReevSpacing.s2),
        ],
        ReevButton(
          label: labels.commitLabel,
          expand: true,
          icon: const Icon(Icons.commit),
          onPressed: canCommit
              ? () {
                  ReevHaptics.fire(ReevHapticKind.medium);
                  onCommit!();
                }
              : null,
        ),
        if (blocked) ...[
          const SizedBox(height: ReevSpacing.s1),
          Semantics(
            liveRegion: true,
            child: Text(
              labels.commitBlockedNote,
              style: type.caption.copyWith(
                color: context.legibleStatus(colors.destructive),
              ),
            ),
          ),
        ],
        const SizedBox(height: ReevSpacing.s2),
        if (pr != null)
          ReevFakeGlass(
            borderRadius: context.shape.lgRadius,
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Wrap(
                  spacing: ReevSpacing.s2,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    ReevBadge(
                      status: ReevBadgeStatus.success,
                      label: labels.prCreated,
                    ),
                    Text(
                      pr!.numberLabel,
                      textDirection: TextDirection.ltr,
                      style: type.monoBase.copyWith(color: colors.foreground),
                    ),
                  ],
                ),
                const SizedBox(height: ReevSpacing.s1),
                ReevPathText(pr!.url),
                const SizedBox(height: ReevSpacing.s2),
                ReevButton(
                  label: labels.openPrLabel,
                  variant: ReevButtonVariant.secondary,
                  size: ReevButtonSize.compact,
                  icon: const Icon(Icons.open_in_new),
                  onPressed: onOpenPr == null ? null : () => onOpenPr!(pr!.url),
                ),
              ],
            ),
          )
        else if (onCreatePr != null)
          ReevButton(
            label: labels.createPrLabel,
            variant: ReevButtonVariant.secondary,
            expand: true,
            icon: const Icon(Icons.call_split),
            onPressed: files.isEmpty ? null : onCreatePr,
          ),
      ],
    );
    return ColoredBox(
      color: colors.background,
      child: ListView(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
        children: [
          if (offline) ...[
            ReevOfflineBanner(label: labels.offlineLabel),
            const SizedBox(height: ReevSpacing.s4),
          ],
          ReevStateView(
            state: state,
            loading: const ReevSkeletonRows(),
            empty: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                vertical: ReevSpacing.s6,
              ),
              child: ReevEmptyState(
                icon: Icons.rate_review_outlined,
                illustration: const ReevPanda(breathing: true),
                title: labels.emptyTitle,
              ),
            ),
            error: ReevErrorState(
              title: labels.errorTitle,
              retryLabel: labels.retryLabel,
              onRetry: onRetry,
            ),
            content: content,
          ),
        ],
      ),
    );
  }
}

/// Restore dry-run sheet: what restoring a message would change, before it
/// does. Edited / deleted / created map to the backend dry-run result.
class ReevRestoreSheet extends StatelessWidget {
  const ReevRestoreSheet({
    super.key,
    required this.title,
    required this.body,
    required this.items,
    required this.kindLabels,
    required this.confirmLabel,
    required this.cancelLabel,
    required this.emptyLabel,
    this.busy = false,
    this.onConfirm,
    this.onCancel,
  });
  final String title;
  final String body;
  final List<ReevRestoreItem> items;

  /// Localized badge text per [ReevRestoreKind].
  final Map<ReevRestoreKind, String> kindLabels;

  /// Existing key chatMessageRestore.
  final String confirmLabel;
  final String cancelLabel;
  final String emptyLabel;
  final bool busy;
  final VoidCallback? onConfirm;
  final VoidCallback? onCancel;

  @override
  Widget build(BuildContext context) {
    final type = context.typography;
    ReevBadgeStatus st(ReevRestoreKind k) => switch (k) {
      ReevRestoreKind.edited => ReevBadgeStatus.progress,
      ReevRestoreKind.deleted => ReevBadgeStatus.destructive,
      ReevRestoreKind.created => ReevBadgeStatus.success,
    };
    return ReevSheet(
      title: Text(title),
      actions: [
        ReevButton(
          label: cancelLabel,
          variant: ReevButtonVariant.ghost,
          onPressed: onCancel,
        ),
        ReevButton(
          label: confirmLabel,
          onPressed: items.isEmpty || busy
              ? null
              : () {
                  ReevHaptics.fire(ReevHapticKind.medium);
                  onConfirm?.call();
                },
        ),
      ],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(body, style: type.base.copyWith(color: _muted(context))),
          const SizedBox(height: ReevSpacing.s3),
          if (items.isEmpty)
            Text(emptyLabel, style: type.sm.copyWith(color: _muted(context)))
          else
            for (final i in items)
              Padding(
                padding: const EdgeInsetsDirectional.only(
                  bottom: ReevSpacing.s2,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    ReevPathText(i.path),
                    const SizedBox(height: ReevSpacing.s1),
                    Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: ReevBadge(
                        status: st(i.kind),
                        label: kindLabels[i.kind] ?? '',
                      ),
                    ),
                  ],
                ),
              ),
          if (busy) ReevProgress(semanticLabel: confirmLabel),
        ],
      ),
    );
  }
}

/// Create-PR sheet: title, body, base, head; success shows number + url.
class ReevPrSheet extends StatelessWidget {
  const ReevPrSheet({
    super.key,
    required this.title,
    required this.titleFieldLabel,
    required this.bodyFieldLabel,
    required this.baseFieldLabel,
    required this.headFieldLabel,
    required this.submitLabel,
    required this.cancelLabel,
    required this.titleController,
    required this.bodyController,
    required this.baseController,
    required this.headController,
    this.busy = false,
    this.error,
    this.onSubmit,
    this.onCancel,
  });
  final String title;
  final String titleFieldLabel;
  final String bodyFieldLabel;
  final String baseFieldLabel;
  final String headFieldLabel;
  final String submitLabel;
  final String cancelLabel;
  final TextEditingController titleController;
  final TextEditingController bodyController;

  /// Branch names are technical text: base and head fields are pinned LTR.
  final TextEditingController baseController;
  final TextEditingController headController;
  final bool busy;

  /// Localized failure line, shown with an alert icon.
  final String? error;
  final VoidCallback? onSubmit;
  final VoidCallback? onCancel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    Widget field(
      String label,
      TextEditingController c, {
      int lines = 1,
      bool ltr = false,
    }) {
      final tf = ReevTextField(controller: c, hint: label, maxLines: lines);
      return Padding(
        padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(label, style: type.caption.copyWith(color: _muted(context))),
            const SizedBox(height: ReevSpacing.s1),
            Semantics(
              label: label,
              textField: true,
              child: ltr
                  ? Directionality(textDirection: TextDirection.ltr, child: tf)
                  : tf,
            ),
          ],
        ),
      );
    }

    return ReevSheet(
      title: Text(title),
      actions: [
        ReevButton(
          label: cancelLabel,
          variant: ReevButtonVariant.ghost,
          onPressed: onCancel,
        ),
        ReevButton(label: submitLabel, onPressed: busy ? null : onSubmit),
      ],
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          field(titleFieldLabel, titleController),
          field(bodyFieldLabel, bodyController, lines: 4),
          field(baseFieldLabel, baseController, ltr: true),
          field(headFieldLabel, headController, ltr: true),
          if (error != null)
            Semantics(
              liveRegion: true,
              child: Row(
                children: [
                  Icon(
                    Icons.error_outline,
                    size: 16,
                    color: context.legibleStatus(colors.destructive),
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  Expanded(
                    child: Text(
                      error!,
                      style: type.sm.copyWith(
                        color: context.legibleStatus(colors.destructive),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          if (busy) ReevProgress(semanticLabel: submitLabel),
        ],
      ),
    );
  }
}
