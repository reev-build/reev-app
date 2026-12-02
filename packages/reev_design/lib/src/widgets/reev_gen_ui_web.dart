import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';
import 'reev_feedback.dart';
import 'reev_states.dart';

/// State of the sandboxed gen-ui WebView card.
enum ReevGenUiWebState {
  /// The WebView is warming up or the model is still emitting the artifact.
  loading,

  /// The WebView crashed or the artifact failed to render.
  error,

  /// Offline and the artifact library is not cached on device.
  libraryMissing,

  /// The WebView content is live (or its snapshot placeholder is showing).
  content,
}

/// User-facing strings for [ReevGenUiWebCard]. All required; feed from
/// ScreensL10n. No English defaults.
class ReevGenUiWebLabels {
  const ReevGenUiWebLabels({
    required this.loadingLabel,
    required this.errorTitle,
    required this.retryLabel,
    required this.libraryMissingTitle,
    required this.libraryMissingBody,
    required this.snapshotLabel,
    required this.expandLabel,
    required this.collapseLabel,
  });

  /// Spoken while the WebView loads.
  final String loadingLabel;

  /// Title of the error state.
  final String errorTitle;

  /// Retry button on the error and library-missing states.
  final String retryLabel;

  /// Title when offline and the artifact library is not on device.
  final String libraryMissingTitle;

  /// Body explaining the library-missing state.
  final String libraryMissingBody;

  /// Spoken for the snapshot placeholder image.
  final String snapshotLabel;

  /// Expand button label/tooltip.
  final String expandLabel;

  /// Collapse button label/tooltip.
  final String collapseLabel;
}

/// Visual wrapper for the sandboxed gen-ui WebView (option B of the gen-ui
/// spec). The WebView itself is owned by the shell and passed as [child];
/// this card supplies the frame: header, loading / error /
/// offline-library-missing states, a snapshot placeholder behind the live
/// view, and an expand/collapse affordance.
///
/// The card never opens URLs or sends messages by itself; interactions are
/// limited to [onRetry] and [onExpandChanged].
class ReevGenUiWebCard extends StatelessWidget {
  const ReevGenUiWebCard({
    super.key,
    required this.state,
    required this.labels,
    this.title,
    this.child,
    this.snapshot,
    this.errorDetail,
    this.onRetry,
    this.expanded = false,
    this.onExpandChanged,
    this.collapsedHeight = 240,
    this.expandedHeight = 560,
  });

  /// Current card state.
  final ReevGenUiWebState state;

  /// Strings, all required (ScreensL10n-fed).
  final ReevGenUiWebLabels labels;

  /// Optional header title (for example the artifact name).
  final String? title;

  /// The live sandboxed WebView, owned by the shell. Ignored unless [state]
  /// is [ReevGenUiWebState.content]; may be null while it warms up, in which
  /// case the [snapshot] placeholder shows.
  final Widget? child;

  /// Snapshot of a previous render, shown behind (or instead of) the live
  /// WebView in the content state.
  final Widget? snapshot;

  /// Optional detail line under the error title.
  final String? errorDetail;

  /// Retry action for the error and library-missing states.
  final VoidCallback? onRetry;

  /// Whether the content area is expanded. Controlled by the caller.
  final bool expanded;

  /// Expand/collapse toggle. The expand button shows only in the content
  /// state when this is set.
  final ValueChanged<bool>? onExpandChanged;

  /// Content height when collapsed.
  final double collapsedHeight;

  /// Content height when expanded.
  final double expandedHeight;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final glass = context.glass;
    final motion = context.motion;
    final hc = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final d = motion.effective(motion.fast);

    final canExpand =
        state == ReevGenUiWebState.content && onExpandChanged != null;

    return Container(
      decoration: BoxDecoration(
        color: glass.surfaceFill(hc),
        borderRadius: BorderRadius.circular(context.shape.lg),
        border: Border.all(color: glass.surfaceBorder),
      ),
      clipBehavior: Clip.antiAlias,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.only(
              start: ReevSpacing.s4,
              end: ReevSpacing.s1,
            ),
            child: Row(
              children: [
                if (title != null)
                  Expanded(
                    child: BidiText(
                      title!,
                      style: type.lg.copyWith(
                        color: colors.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  )
                else
                  const Spacer(),
                if (canExpand)
                  Semantics(
                    button: true,
                    expanded: expanded,
                    label: expanded ? labels.collapseLabel : labels.expandLabel,
                    child: IconButton(
                      tooltip: expanded
                          ? labels.collapseLabel
                          : labels.expandLabel,
                      onPressed: () => onExpandChanged!(!expanded),
                      icon: Icon(
                        expanded ? Icons.unfold_less : Icons.unfold_more,
                        color: colors.foregroundSubtle,
                      ),
                      constraints: const BoxConstraints(
                        minWidth: ReevSpacing.minTouchTarget,
                        minHeight: ReevSpacing.minTouchTarget,
                      ),
                    ),
                  ),
              ],
            ),
          ),
          AnimatedSwitcher(
            duration: d,
            switchInCurve: motion.curve,
            switchOutCurve: ReevMotion.curveIn,
            child: SizedBox(
              key: ValueKey(state),
              width: double.infinity,
              child: switch (state) {
                ReevGenUiWebState.loading => _loading(context),
                ReevGenUiWebState.error => _status(
                  context,
                  icon: Icons.error_outline,
                  title: labels.errorTitle,
                  body: errorDetail,
                ),
                ReevGenUiWebState.libraryMissing => _status(
                  context,
                  icon: Icons.cloud_off_outlined,
                  title: labels.libraryMissingTitle,
                  body: labels.libraryMissingBody,
                ),
                ReevGenUiWebState.content => _content(context),
              },
            ),
          ),
        ],
      ),
    );
  }

  Widget _loading(BuildContext context) {
    return Semantics(
      liveRegion: true,
      label: labels.loadingLabel,
      child: SizedBox(
        height: collapsedHeight,
        child: const Padding(
          padding: EdgeInsetsDirectional.all(ReevSpacing.s4),
          child: ReevSkeletonRows(count: 3, leading: false),
        ),
      ),
    );
  }

  Widget _status(
    BuildContext context, {
    required IconData icon,
    required String title,
    String? body,
  }) {
    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: collapsedHeight),
      child: ReevEmptyState(
        icon: icon,
        title: title,
        body: body,
        action: onRetry == null
            ? null
            : ReevButton(
                label: labels.retryLabel,
                variant: ReevButtonVariant.ghost,
                size: ReevButtonSize.compact,
                onPressed: onRetry,
              ),
      ),
    );
  }

  Widget _content(BuildContext context) {
    final motion = context.motion;
    return AnimatedContainer(
      duration: motion.effective(motion.fast),
      curve: motion.curve,
      height: expanded ? expandedHeight : collapsedHeight,
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (snapshot != null)
            Semantics(label: labels.snapshotLabel, child: snapshot!),
          ?child,
        ],
      ),
    );
  }
}
