import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_bidi.dart';
import 'reev_badge.dart';
import 'reev_feedback.dart';
import 'reev_panda.dart';
import 'reev_states.dart';

/// Subagent tree: nested live status, collapse, cancel.
/// Spec: docs/SPEC_SUBAGENTS.md.

enum ReevSubagentStatus { queued, running, done, failed, canceled }

class ReevSubagent {
  const ReevSubagent({
    required this.id,
    required this.name,
    this.detail = '',
    this.status = ReevSubagentStatus.queued,
    this.children = const [],
  });
  final String id;
  final String name;

  /// One-line live detail ("editing lib/main.dart").
  final String detail;
  final ReevSubagentStatus status;
  final List<ReevSubagent> children;
}

/// Localized status labels for the subagent badges.
typedef ReevSubagentStatusLabels = ({
  String queued,
  String running,
  String done,
  String failed,
  String canceled,
});

/// Nested tree of running subagents. Running nodes show a pulsing status
/// dot (static under reduced motion) plus a spoken ReevBadge; a cancel
/// affordance with a 44 hit area appears on queued/running nodes. Parent
/// rows collapse their subtree with a directional chevron.
class ReevSubagentTree extends StatefulWidget {
  const ReevSubagentTree({
    super.key,
    required this.roots,
    required this.statusLabels,
    required this.cancelLabel,
    this.onCancel,
    this.scrollable = false,
    this.padding = EdgeInsets.zero,
    this.header = const [],
  });

  final List<ReevSubagent> roots;

  /// When true the tree owns a ListView.builder over its flattened visible
  /// nodes (only visible rows are built, and the status pulse repaints only
  /// those). [header] widgets are placed before the first node. When false
  /// it stays a Column for embedding in another scroll view.
  final bool scrollable;
  final EdgeInsetsGeometry padding;
  final List<Widget> header;

  /// Localized status badge text (ScreensL10n subagentQueued/Running/Done/
  /// Failed/Canceled).
  final ReevSubagentStatusLabels statusLabels;

  /// Cancel tooltip (ScreensL10n.subagentsCancelTooltip).
  final String cancelLabel;
  final ValueChanged<String>? onCancel;

  @override
  State<ReevSubagentTree> createState() => _ReevSubagentTreeState();
}

class _ReevSubagentTreeState extends State<ReevSubagentTree>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;
  final Set<String> _collapsed = {};

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: ReevMotion.pulseD);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.stop();
    } else {
      _c.repeat(reverse: true);
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (widget.scrollable) {
      final flat = <(ReevSubagent, int)>[];
      void walk(ReevSubagent a, int depth) {
        flat.add((a, depth));
        if (!_collapsed.contains(a.id)) {
          for (final c in a.children) {
            walk(c, depth + 1);
          }
        }
      }

      for (final r in widget.roots) {
        walk(r, 0);
      }
      final head = widget.header.length;
      return AnimatedBuilder(
        animation: _c,
        builder: (context, _) => ListView.builder(
          padding: widget.padding,
          itemCount: head + flat.length,
          itemBuilder: (context, i) {
            if (i < head) return widget.header[i];
            final (a, depth) = flat[i - head];
            return _row(a, depth);
          },
        ),
      );
    }
    return AnimatedBuilder(
      animation: _c,
      builder: (context, _) =>
          Column(children: [for (final r in widget.roots) ..._node(r, 0)]),
    );
  }

  List<Widget> _node(ReevSubagent a, int depth) => [
    _row(a, depth),
    if (!_collapsed.contains(a.id))
      for (final c in a.children) ..._node(c, depth + 1),
  ];

  Widget _row(ReevSubagent a, int depth) {
    final colors = context.colors;
    final typography = context.typography;
    final collapsed = _collapsed.contains(a.id);
    final running = a.status == ReevSubagentStatus.running;
    final pulse = running && !_c.isDismissed ? 0.5 + 0.5 * _c.value : 1.0;
    final sl = widget.statusLabels;
    final (Color dot, ReevBadgeStatus badge, String label) = switch (a.status) {
      ReevSubagentStatus.queued => (
        colors.foregroundSubtlest,
        ReevBadgeStatus.idle,
        sl.queued,
      ),
      ReevSubagentStatus.running => (
        reevAccentOn(colors, colors.background),
        ReevBadgeStatus.progress,
        sl.running,
      ),
      ReevSubagentStatus.done => (
        colors.success,
        ReevBadgeStatus.success,
        sl.done,
      ),
      ReevSubagentStatus.failed => (
        colors.destructive,
        ReevBadgeStatus.destructive,
        sl.failed,
      ),
      ReevSubagentStatus.canceled => (
        colors.warning,
        ReevBadgeStatus.warning,
        sl.canceled,
      ),
    };
    final cancellable = a.status == ReevSubagentStatus.queued || running;
    final row = Padding(
      padding: EdgeInsetsDirectional.only(start: depth * ReevSpacing.s5),
      child: ConstrainedBox(
        constraints: const BoxConstraints(
          minHeight: ReevSpacing.minTouchTarget,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (a.children.isNotEmpty)
              Semantics(
                button: true,
                expanded: !collapsed,
                label: a.name,
                excludeSemantics: true,
                onTap: () => setState(
                  () => collapsed
                      ? _collapsed.remove(a.id)
                      : _collapsed.add(a.id),
                ),
                child: InkWell(
                  onTap: () => setState(
                    () => collapsed
                        ? _collapsed.remove(a.id)
                        : _collapsed.add(a.id),
                  ),
                  child: SizedBox.square(
                    dimension: ReevSpacing.minTouchTarget,
                    child: ReevDirectionalIcon(
                      collapsed
                          ? Icons.chevron_right_rounded
                          : Icons.expand_more_rounded,
                      size: 18,
                      color: colors.foregroundSubtle,
                    ),
                  ),
                ),
              )
            else
              const SizedBox(width: ReevSpacing.s5),
            // Top-align the status dot with the name line: the row is now as
            // tall as name + detail + badge, and a centered dot lands at badge
            // height, reading as an inset in RTL.
            Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              child: Opacity(
                opacity: pulse,
                child: Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(color: dot, shape: BoxShape.circle),
                ),
              ),
            ),
            const SizedBox(width: ReevSpacing.s2),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  // Names wrap without a line cap so long names never
                  // ellipsize at large text scales.
                  Text(a.name, style: typography.base),
                  if (a.detail.isNotEmpty)
                    Text(
                      a.detail,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textDirection: firstStrongDirection(a.detail),
                      style: typography.xs.copyWith(
                        color: reevLegibleText(
                          colors.foregroundSubtlest,
                          colors.background,
                          colors.foreground,
                        ),
                      ),
                    ),
                  // Badge and cancel live under the name so the name column
                  // keeps the full row width at large text scales.
                  Row(
                    children: [
                      ReevBadge(status: badge, label: label),
                      const Spacer(),
                      if (cancellable)
                        IconButton(
                          tooltip: widget.cancelLabel,
                          constraints: const BoxConstraints(
                            minWidth: ReevSpacing.minTouchTarget,
                            minHeight: ReevSpacing.minTouchTarget,
                          ),
                          icon: Icon(
                            Icons.close_rounded,
                            size: 18,
                            color: colors.foregroundSubtle,
                          ),
                          onPressed: widget.onCancel == null
                              ? null
                              : () => widget.onCancel!(a.id),
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
    return row;
  }
}

/// Subagent tree screen with its states.
class ReevSubagentTreeView extends StatelessWidget {
  const ReevSubagentTreeView({
    super.key,
    required this.state,
    required this.statusLabels,
    required this.cancelLabel,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.offlineLabel,
    this.offline = false,
    this.roots = const [],
    this.onCancel,
    this.onRetry,
  });

  final ReevViewState state;
  final bool offline;
  final List<ReevSubagent> roots;
  final ReevSubagentStatusLabels statusLabels;
  final String cancelLabel;
  final ValueChanged<String>? onCancel;
  final VoidCallback? onRetry;
  final String emptyTitle;
  final String errorTitle;
  final String retryLabel;
  final String offlineLabel;

  @override
  Widget build(BuildContext context) {
    final content = ReevSubagentTree(
      scrollable: true,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      header: [
        if (offline) ...[
          ReevOfflineBanner(label: offlineLabel),
          const SizedBox(height: ReevSpacing.s4),
        ],
      ],
      roots: roots,
      statusLabels: statusLabels,
      cancelLabel: cancelLabel,
      onCancel: onCancel,
    );
    return ReevStateView(
      state: state,
      empty: ReevEmptyState(
        icon: Icons.account_tree_outlined,
        illustration: const ReevPanda(breathing: true),
        title: emptyTitle,
      ),
      error: ReevErrorState(
        title: errorTitle,
        retryLabel: retryLabel,
        onRetry: onRetry,
      ),
      content: content,
    );
  }
}
