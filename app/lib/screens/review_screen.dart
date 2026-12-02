import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show formatCount;
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import '../shell/review_hub.dart';

/// Turn review screen: files changed in one turn with apply/discard,
/// restore, secrets scan, commit and pull request, over host/review/*
/// (see shell/review_hub.dart). Strings ride existing reev_l10n keys.
class ReviewScreen extends ConsumerWidget {
  const ReviewScreen({super.key, required this.turnId, this.sessionId});
  final String turnId;
  final String? sessionId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final colors = context.colors;
    final prov = reviewProvider((turnId, sessionId));
    final s = ref.watch(prov);
    final ctl = ref.read(prov.notifier);

    Widget body;
    if (s.loading) {
      body = const Center(child: CircularProgressIndicator());
    } else if (s.notFound) {
      body = ReevEmptyState(title: r.rewindErrorTitle, icon: Icons.search_off);
    } else if (s.files.isEmpty) {
      body = ReevEmptyState(title: r.rewindEmptyTitle, icon: Icons.check_circle_outline);
    } else {
      body = ListView(
        padding: const EdgeInsetsDirectional.all(12),
        children: [
          _CiHeader(ci: s.ci),
          for (final f in s.files) _FileCard(f: f, prov: prov),
          const SizedBox(height: 8),
          _SecretsSection(prov: prov),
          const SizedBox(height: 8),
          _ActionsBar(prov: prov),
        ],
      );
    }
    if (s.lastMessage != null) {
      body = Column(children: [
        ReevBanner(
            kind: ReevBannerKind.info,
            message: s.lastMessage!,
            dismissTooltip: r.chatElicitationDismiss,
            onDismiss: () {}),
        Expanded(child: body),
      ]);
    }
    return Scaffold(
      backgroundColor: colors.background,
      appBar: AppBar(
        title: Text(r.sidePaneReview),
        actions: [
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
}

class _CiHeader extends ConsumerWidget {
  const _CiHeader({required this.ci});
  final ReviewCi ci;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (ci.state == ReviewCiState.none) return const SizedBox.shrink();
    final r = context.r;
    final (status, label) = switch (ci.state) {
      // Backend states are none|pending|passing|failing (no "running").
      ReviewCiState.pending => (ReevBadgeStatus.warning, r.reviewCiPending),
      ReviewCiState.passing => (ReevBadgeStatus.success, r.reviewCiPassing),
      ReviewCiState.failing => (ReevBadgeStatus.destructive, r.reviewCiFailing),
      ReviewCiState.none => (ReevBadgeStatus.idle, r.reviewCiNone),
    };
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: 8),
      child: Row(children: [
        ReevBadge(status: status, label: ci.checkName ?? label),
        const Spacer(),
        if (ci.url != null)
          IconButton(
            tooltip: r.reviewCiLabel,
            onPressed: () => launchUrl(Uri.parse(ci.url!),
                mode: LaunchMode.externalApplication),
            icon: const Icon(Icons.open_in_new),
          ),
      ]),
    );
  }
}

class _FileCard extends ConsumerWidget {
  const _FileCard({required this.f, required this.prov});
  final ReviewFile f;
  final ReviewProv prov;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final colors = context.colors;
    final type = context.typography;
    final s = ref.watch(prov);
    final ctl = ref.read(prov.notifier);
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: 8),
      child: ReevFakeGlass(
      borderRadius: context.shape.lgRadius,
      padding: const EdgeInsetsDirectional.all(12),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          Expanded(
            child: BidiText(f.path,
                style: type.sm.copyWith(color: colors.foreground),
                maxLines: 1,
                overflow: TextOverflow.ellipsis),
          ),
          if (f.countsKnown)
            BidiText('+${formatCount(f.added)} -${formatCount(f.removed)}',
                style: type.xs.copyWith(color: colors.foregroundSubtle)),
        ]),
        const SizedBox(height: 8),
        Row(children: [
          if (f.binary)
            ReevBadge(status: ReevBadgeStatus.idle, label: 'binary'),
          if (f.fromShellCommand)
            ReevBadge(status: ReevBadgeStatus.idle, label: 'shell'),
          const Spacer(),
          ReevButton(
            variant: ReevButtonVariant.ghost,
            onPressed: s.busy ? null : () => ctl.discard(f.path),
            label: r.gitActionDiscard,
          ),
          const SizedBox(width: 8),
          ReevButton(
            onPressed: s.busy ? null : () => ctl.applyPatch(f.path),
            label: r.chatChangeSummaryReview,
          ),
        ]),
      ]),
      ),
    );
  }
}

class _SecretsSection extends ConsumerWidget {
  const _SecretsSection({required this.prov});
  final ReviewProv prov;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final colors = context.colors;
    final r = context.r;
    final s = ref.watch(prov);
    final ctl = ref.read(prov.notifier);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      if (s.secrets == null && !s.secretsFailed)
        ReevButton(
          variant: ReevButtonVariant.secondary,
          onPressed: () => ctl.scanSecrets(),
          label: r.reviewScanSecrets,
        ),
      if (s.secretsFailed)
        ReevBanner(
            kind: ReevBannerKind.destructive,
            // No arb key yet (requested as reviewSecretsScanFailed).
            message: 'Secret scan failed; commit is disabled.'),
      if (s.secrets != null && s.secrets!.isNotEmpty)
        ReevFakeGlass(
          borderRadius: context.shape.lgRadius,
          padding: const EdgeInsetsDirectional.all(12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              for (final h in s.secrets!)
                BidiText('${h.path}:${h.line} (${h.kind})',
                    style: context.typography.sm
                        .copyWith(color: colors.destructive)),
            ],
          ),
        ),
    ]);
  }
}

class _ActionsBar extends ConsumerWidget {
  const _ActionsBar({required this.prov});
  final ReviewProv prov;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final s = ref.watch(prov);
    final ctl = ref.read(prov.notifier);
    return Wrap(spacing: 8, runSpacing: 8, children: [
      ReevButton(
        variant: ReevButtonVariant.secondary,
        onPressed: s.busy
            ? null
            : () async {
                final entries = await ctl.restoreDryRun();
                if (!context.mounted || entries.isEmpty) return;
                final ok = await showReevConfirm(
                  context: context,
                  title: r.chatMessageRestore,
                  message: r.rewindFilesWillChange(entries.length),
                  confirmLabel: r.chatMessageRestore,
                  cancelLabel: r.screensCancel,
                );
                if (ok == true) await ctl.restore();
              },
        label: r.chatMessageRestore,
      ),
      ReevButton(
        onPressed: s.canCommit ? () => ctl.commit() : null,
        label: r.gitActionCommit,
      ),
      if (s.githubTokenAvailable && s.commitHash != null && s.prUrl == null)
        ReevButton(
          variant: ReevButtonVariant.secondary,
          onPressed: s.busy ? null : () => ctl.createPullRequest(),
          label: r.reviewCreatePr,
        ),
      if (s.prUrl != null)
        ReevButton(
          variant: ReevButtonVariant.ghost,
          onPressed: () => launchUrl(Uri.parse(s.prUrl!),
              mode: LaunchMode.externalApplication),
          label: r.reviewOpenPr,
        ),
    ]);
  }
}
