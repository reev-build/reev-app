import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show formatCount, ReevL10n;
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import '../shell/review_hub.dart';

/// Turn review screen, built on the reev_design review-page kit
/// (ReevReviewPage + ReevRestoreSheet) over host/review/* (see
/// shell/review_hub.dart). Strings ride existing reev_l10n keys.
class ReviewScreen extends ConsumerWidget {
  /// [turnId] null reviews the session's latest turn (delta-40: the hub
  /// resolves it when turnId is omitted).
  const ReviewScreen({super.key, this.turnId, this.sessionId});
  final String? turnId;
  final String? sessionId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final colors = context.colors;
    final prov = reviewProvider((turnId, sessionId));
    final s = ref.watch(prov);
    final ctl = ref.read(prov.notifier);

    final state = s.loading
        ? ReevViewState.loading
        : s.notFound
            ? ReevViewState.error
            : s.files.isEmpty
                ? ReevViewState.empty
                : ReevViewState.content;

    var added = 0, removed = 0;
    for (final f in s.files) {
      added += f.added;
      removed += f.removed;
    }

    Widget body = ReevReviewPage(
      state: state,
      labels: reevReviewLabels(r, s.files.length, added, removed),
      files: [
        for (final f in s.files)
          ReevReviewFile(
            path: f.path,
            // The hub reports text/binary, not git status; text files show
            // as modified (decision + counts carry the real state).
            kind: f.binary ? ReevFileKind.binary : ReevFileKind.modified,
            addedLabel: f.countsKnown ? '+${formatCount(f.added)}' : '',
            removedLabel: f.countsKnown ? '-${formatCount(f.removed)}' : '',
            busy: s.busy,
          ),
      ],
      secrets: [
        for (final h in s.secrets ?? const <SecretHit>[])
          ReevSecretFinding(
              path: h.path, lineLabel: '${h.line}', kind: h.kind),
      ],
      ci: ReevCiStatus(
        state: switch (s.ci.state) {
          ReviewCiState.none => ReevCiState.none,
          ReviewCiState.pending => ReevCiState.pending,
          ReviewCiState.passing => ReevCiState.passing,
          ReviewCiState.failing => ReevCiState.failing,
        },
        checkName: s.ci.checkName,
        failedLogTail: s.ci.failedLogTail,
      ),
      pr: s.prUrl == null
          ? null
          : ReevPrResult(
              numberLabel: _prNumberLabel(s.prUrl!), url: s.prUrl!),
      committing: s.busy,
      onApply: (p) => ctl.applyPatch(p),
      onDiscard: (p) => ctl.discard(p),
      onCommit: s.canCommit ? () => ctl.commit() : null,
      onCreatePr:
          s.githubTokenAvailable && s.commitHash != null && s.prUrl == null
              ? () => ctl.createPullRequest()
              : null,
      onOpenPr: (url) =>
          launchUrl(Uri.parse(url), mode: LaunchMode.externalApplication),
      onRetry: () => ctl.refresh(),
    );

    final banners = <Widget>[
      // Overlay 84: turnSummary notes carry WHY git data is absent
      // (noGit=true); the banner is localized, the raw note is not shown.
      if (!s.gitAvailable)
        ReevBanner(
            kind: ReevBannerKind.info,
            message: r.reviewGitUnavailable,
            dismissTooltip: r.chatElicitationDismiss,
            onDismiss: () {}),
      // Files changed by a command have no pre-image when the device has no git binary, so they are
      // listed and cannot be previewed or rewound. The banner above says git operations are disabled,
      // which is true and adjacent; this one says what it means for the file in front of him.
      if (s.bashChangesNotRewindable)
        ReevBanner(
            kind: ReevBannerKind.info,
            message: r.reviewBashChangesNotRewindable,
            dismissTooltip: r.chatElicitationDismiss,
            onDismiss: () {}),
      if (s.secretsFailed)
        ReevBanner(
            kind: ReevBannerKind.destructive,
            message: r.reviewSecretsScanFailed,
            dismissTooltip: r.chatElicitationDismiss,
            onDismiss: () {}),
      if (s.lastMessage != null)
        ReevBanner(
            kind: ReevBannerKind.info,
            message: s.lastMessage!,
            dismissTooltip: r.chatElicitationDismiss,
            onDismiss: () {}),
    ];
    if (banners.isNotEmpty) {
      body = Column(children: [...banners, Expanded(child: body)]);
    }

    return Scaffold(
      backgroundColor: colors.background,
      appBar: AppBar(
        title: Text(r.sidePaneReview),
        actions: [
          if (s.secrets == null && !s.secretsFailed)
            IconButton(
              tooltip: r.reviewScanSecrets,
              onPressed: () => ctl.scanSecrets(),
              icon: const Icon(Icons.shield_outlined),
            ),
          IconButton(
            tooltip: r.chatMessageRestore,
            onPressed: () => _restore(context, ref, ctl),
            icon: const Icon(Icons.restore),
          ),
          IconButton(
            tooltip: r.screensRetry,
            onPressed: () => ctl.refresh(),
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: SafeArea(child: body),
    );
  }

  Future<void> _restore(
      BuildContext context, WidgetRef ref, ReviewController ctl) async {
    final r = context.r;
    final entries = await ctl.restoreDryRun();
    if (!context.mounted) return;
    await showReevSheet<void>(
      context: context,
      builder: (ctx) => ReevRestoreSheet(
        title: r.reviewRestoreTitle,
        body: r.reviewRestoreBody,
        items: [
          for (final e in entries)
            ReevRestoreItem(
              e.path,
              switch (e.kind) {
                'created' => ReevRestoreKind.created,
                'deleted' => ReevRestoreKind.deleted,
                _ => ReevRestoreKind.edited,
              },
            ),
        ],
        kindLabels: {
          ReevRestoreKind.edited: r.reviewRestoreEdited,
          ReevRestoreKind.deleted: r.reviewRestoreDeleted,
          ReevRestoreKind.created: r.reviewRestoreCreated,
        },
        confirmLabel: r.chatMessageRestore,
        cancelLabel: r.commonCancel,
        emptyLabel: r.reviewRestoreEmpty,
        onConfirm: () async {
          Navigator.of(ctx).pop();
          await ctl.restore();
        },
        onCancel: () => Navigator.of(ctx).pop(),
      ),
    );
  }

  static String _prNumberLabel(String url) {
    final tail = url.split('/').last;
    return RegExp(r'^\d+$').hasMatch(tail) ? '#$tail' : '';
  }
}

/// [ReevReviewLabels] from the generated catalog (final i18n catalog keys).
ReevReviewLabels reevReviewLabels(ReevL10n r, int count, int added, int removed) =>
    ReevReviewLabels(
      title: r.reviewTitle,
      filesTitle: r.reviewFilesTitle,
      summary: r.reviewSummary(count, added, removed),
      kindAdded: r.reviewKindAdded,
      kindModified: r.reviewKindModified,
      kindDeleted: r.reviewKindDeleted,
      kindRenamed: r.reviewKindRenamed,
      kindBinary: r.reviewKindBinary,
      applyLabel: r.reviewApply,
      discardLabel: r.gitActionDiscard,
      decisionApplied: r.reviewDecisionApplied,
      decisionDiscarded: r.reviewDecisionDiscarded,
      discardConfirmTitle: r.reviewDiscardConfirmTitle,
      discardConfirmBody: r.reviewDiscardConfirmBody,
      discardConfirmAction: r.reviewDiscardConfirmAction,
      cancelLabel: r.commonCancel,
      expandLabel: r.reviewShowChanges,
      collapseLabel: r.reviewHideChanges,
      binaryNote: r.reviewBinaryNote,
      noHunksNote: r.reviewNoHunksNote,
      lineAddedLabel: r.reviewLineAdded,
      lineRemovedLabel: r.reviewLineRemoved,
      secretsTitle: r.reviewSecretsTitle,
      secretsBody: r.reviewSecretsBody,
      secretLine: (lineLabel) => r.reviewSecretLine(int.tryParse(lineLabel) ?? 0),
      commitLabel: r.gitActionCommit,
      commitBlockedNote: r.reviewCommitBlockedNote,
      createPrLabel: r.reviewPageCreatePr,
      prCreated: r.reviewPagePrCreated,
      openPrLabel: r.reviewPageOpenPr,
      ciNone: r.reviewPageCiNone,
      ciPending: r.reviewPageCiPending,
      ciPassing: r.reviewPageCiPassing,
      ciFailing: r.reviewPageCiFailing,
      ciLogTitle: r.reviewCiLogTitle,
      emptyTitle: r.reviewEmptyTitle,
      errorTitle: r.reviewErrorTitle,
      retryLabel: r.screensRetry,
      offlineLabel: r.reviewOffline,
      progressLabel: r.reviewProgress,
    );
