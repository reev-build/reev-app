import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';
import 'reev_feedback.dart';
import '../tokens/reev_legible.dart';

/// Error state: icon, title, optional body and technical details, and a retry
/// action. Mirrors [ReevEmptyState] so empty, loading and error look related.
class ReevErrorState extends StatelessWidget {
  const ReevErrorState({
    super.key,
    required this.title,
    this.body,
    this.details,
    this.detailsLabel,
    this.retryLabel,
    this.onRetry,
    this.icon = Icons.error_outline,
  });
  final String title;
  final String? body;

  /// Technical text (error code, message). Always shown LTR and selectable.
  final String? details;

  /// Spoken label of the details field (l10n, e.g. "Error details"). Falls back
  /// to the title so the selectable node is never unlabelled.
  final String? detailsLabel;
  final String? retryLabel;
  final VoidCallback? onRetry;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      container: true,
      liveRegion: true,
      label: stripBidiControls(title),
      child: Center(
        child: SingleChildScrollView(
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 360),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  width: 56,
                  height: 56,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: c.destructive.withValues(alpha: 0.14),
                  ),
                  child: Icon(icon, size: 28, color: c.destructive),
                ),
                const SizedBox(height: ReevSpacing.s3),
                Text(
                  title,
                  textAlign: TextAlign.center,
                  style: t.lg.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                if (body != null) ...[
                  const SizedBox(height: ReevSpacing.s2),
                  Text(
                    body!,
                    textAlign: TextAlign.center,
                    style: t.base.copyWith(
                      color: reevLegibleText(
                        c.foregroundSubtle,
                        c.background,
                        c.foreground,
                      ),
                    ),
                  ),
                ],
                if (details != null) ...[
                  const SizedBox(height: ReevSpacing.s3),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: Container(
                      width: double.infinity,
                      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                      decoration: BoxDecoration(
                        color: c.background,
                        borderRadius: context.shape.lgRadius,
                        border: Border.all(color: c.border),
                      ),
                      child: Semantics(
                        label: detailsLabel ?? stripBidiControls(title),
                        child: SelectableText(
                          details!,
                          maxLines: 4,
                          style: t.monoBase.copyWith(
                            color: reevLegibleText(
                              c.foregroundSubtle,
                              c.background,
                              c.foreground,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
                if (onRetry != null && retryLabel != null) ...[
                  const SizedBox(height: ReevSpacing.s4),
                  ReevButton(
                    label: retryLabel!,
                    icon: const Icon(Icons.refresh),
                    onPressed: onRetry,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A list of skeleton rows (avatar or icon block, two text lines, optional
/// trailing block). Hidden from semantics; announces [semanticLabel] once as a
/// live "loading" message. Static under reduced motion (via [ReevSkeleton]).
class ReevSkeletonRows extends StatelessWidget {
  const ReevSkeletonRows({
    super.key,
    this.count = 5,
    this.leading = true,
    this.trailing = false,
    this.semanticLabel,
  });
  final int count;
  final bool leading;
  final bool trailing;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final r = context.shape.mdRadius;
    return Semantics(
      container: true,
      liveRegion: true,
      label: semanticLabel,
      child: ExcludeSemantics(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var i = 0; i < count; i++)
              Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s3,
                  vertical: ReevSpacing.s2,
                ),
                child: Row(
                  children: [
                    if (leading) ...[
                      ReevSkeleton(width: 32, height: 32, radius: r),
                      const SizedBox(width: ReevSpacing.s3),
                    ],
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          // Vary widths a little so rows do not look cloned.
                          FractionallySizedBox(
                            widthFactor: 0.55 + 0.08 * (i % 3),
                            child: const ReevSkeleton(height: 12),
                          ),
                          const SizedBox(height: ReevSpacing.s2),
                          FractionallySizedBox(
                            widthFactor: 0.3 + 0.1 * (i % 2),
                            child: const ReevSkeleton(height: 10),
                          ),
                        ],
                      ),
                    ),
                    if (trailing) ...[
                      const SizedBox(width: ReevSpacing.s3),
                      const ReevSkeleton(width: 28, height: 10),
                    ],
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

enum ReevViewState { loading, empty, error, content }

/// Switches between loading, empty, error and content with a short
/// cross-fade (none under reduced motion). Gives every screen the same four
/// states without per-screen glue.
class ReevStateView extends StatelessWidget {
  const ReevStateView({
    super.key,
    required this.state,
    required this.content,
    this.loading,
    this.empty,
    this.error,
  });
  final ReevViewState state;
  final Widget content;
  final Widget? loading;
  final Widget? empty;
  final Widget? error;

  @override
  Widget build(BuildContext context) {
    final child = switch (state) {
      ReevViewState.loading => loading ?? const ReevSkeletonRows(),
      ReevViewState.empty => empty ?? const SizedBox.shrink(),
      ReevViewState.error => error ?? const SizedBox.shrink(),
      ReevViewState.content => content,
    };
    return AnimatedSwitcher(
      duration: context.motion.effective(ReevMotion.baseD),
      switchInCurve: ReevMotion.curveOut,
      layoutBuilder: (cur, prev) => Stack(
        alignment: AlignmentDirectional.topStart,
        children: [...prev, ?cur],
      ),
      child: KeyedSubtree(key: ValueKey(state), child: child),
    );
  }
}

// ---------------------------------------------------------------------------
// Setup health checklist ("Fix it")
// ---------------------------------------------------------------------------

enum ReevSetupStatus { ok, warning, error, pending, checking }

class ReevSetupItem {
  const ReevSetupItem({
    required this.title,
    required this.status,
    this.subtitle,
    this.fixLabel,
    this.onFix,
    this.statusLabel,
  });
  final String title;
  final ReevSetupStatus status;
  final String? subtitle;

  /// Shown as a compact "Fix it" button when the status is not ok.
  final String? fixLabel;
  final VoidCallback? onFix;

  /// Spoken status ("Ready", "Needs attention"...). Always provide it: color
  /// and icon alone must not carry the meaning.
  final String? statusLabel;
}

/// Setup health: a summary line with a segmented bar, then one row per check
/// with a status icon, text and an inline fix action. Rows are 56 high with a
/// 44 hit area for the action. RTL-aware; status is never color-only.
class ReevSetupChecklist extends StatelessWidget {
  const ReevSetupChecklist({
    super.key,
    required this.items,
    required this.summary,
  });
  final List<ReevSetupItem> items;

  /// Localized summary, e.g. "3 of 5 ready".
  final String summary;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final ready = items.where((i) => i.status == ReevSetupStatus.ok).length;
    final r = context.shape.x2lRadius;
    return Semantics(
      container: true,
      label: summary,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.card,
          borderRadius: r,
          border: Border.all(color: c.cardBorder),
        ),
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(16, 14, 12, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                summary,
                style: t.base.copyWith(
                  color: c.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              Row(
                children: [
                  for (var i = 0; i < items.length; i++) ...[
                    if (i > 0) const SizedBox(width: 3),
                    Expanded(
                      child: Container(
                        height: 4,
                        decoration: BoxDecoration(
                          color: items[i].status == ReevSetupStatus.ok
                              ? c.success
                              : c.border,
                          borderRadius: context.shape.fullRadius,
                        ),
                      ),
                    ),
                  ],
                ],
              ),
              const SizedBox(height: ReevSpacing.s2),
              for (final i in items) _SetupRow(item: i),
              if (ready == items.length && items.isNotEmpty)
                const SizedBox(height: ReevSpacing.s1),
            ],
          ),
        ),
      ),
    );
  }
}

class _SetupRow extends StatelessWidget {
  const _SetupRow({required this.item});
  final ReevSetupItem item;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final (IconData icon, Color color) = switch (item.status) {
      ReevSetupStatus.ok => (Icons.check_circle, c.success),
      ReevSetupStatus.warning => (
        Icons.warning_amber_rounded,
        reevLegibleOn(c.warning, c.background, c.foreground, min: 3.0),
      ),
      ReevSetupStatus.error => (Icons.cancel, c.destructive),
      ReevSetupStatus.pending => (
        Icons.radio_button_unchecked,
        c.foregroundSubtle,
      ),
      ReevSetupStatus.checking => (Icons.sync, c.iconBlue),
    };
    final showFix =
        item.status != ReevSetupStatus.ok &&
        item.status != ReevSetupStatus.checking &&
        item.fixLabel != null;
    return Semantics(
      container: true,
      label: [
        stripBidiControls(item.title),
        if (item.statusLabel != null) item.statusLabel!,
      ].join(', '),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 56),
        child: Row(
          children: [
            ExcludeSemantics(child: Icon(icon, size: 22, color: color)),
            const SizedBox(width: ReevSpacing.s3),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  BidiText(
                    item.title,
                    style: t.base.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                  if (item.subtitle != null)
                    BidiText(
                      item.subtitle!,
                      style: t.sm.copyWith(
                        color: reevLegibleText(
                          c.foregroundSubtle,
                          c.background,
                          c.foreground,
                        ),
                      ),
                    ),
                ],
              ),
            ),
            if (showFix) ...[
              const SizedBox(width: ReevSpacing.s2),
              ReevButton(
                label: item.fixLabel!,
                variant: item.status == ReevSetupStatus.error
                    ? ReevButtonVariant.primary
                    : ReevButtonVariant.secondary,
                size: ReevButtonSize.compact,
                onPressed: item.onFix,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
