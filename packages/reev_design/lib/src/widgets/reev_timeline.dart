import 'package:flutter/rendering.dart' show ScrollDirection;
import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_feedback.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import '../tokens/reev_legible.dart';

/// Lazy chat timeline (foundations 5.2). Row identity is the caller's row id
/// (ValueKey + findItemIndexCallback keep state across inserts). Sticks to
/// the bottom while the user is at the bottom, detaches the moment they
/// scroll up, and shows a "jump to latest" pill while detached.
class ReevTimeline extends StatefulWidget {
  const ReevTimeline({
    super.key,
    required this.itemCount,
    required this.idAt,
    required this.itemBuilder,
    required this.jumpToLatestLabel,
    this.controller,
    this.padding = const EdgeInsetsDirectional.symmetric(
      horizontal: ReevSpacing.s3,
      vertical: ReevSpacing.s2,
    ),
    this.rowGap = ReevSpacing.s3,
    this.bottomPadding = 0,
    this.topPadding = 0,
  });

  final int itemCount;

  /// Stable id of row [index] (e.g. V4 snapshot row id).
  final Object Function(int index) idAt;
  final Widget Function(BuildContext context, int index) itemBuilder;

  /// Localized label of the jump pill (also its semantics label).
  final String jumpToLatestLabel;
  final ScrollController? controller;
  final EdgeInsetsGeometry padding;
  final double rowGap;

  /// Extra space so rows scroll under a floating header/nav/composer.
  final double topPadding;
  final double bottomPadding;

  @override
  State<ReevTimeline> createState() => _ReevTimelineState();
}

class _ReevTimelineState extends State<ReevTimeline> {
  late ScrollController _c = widget.controller ?? ScrollController();
  bool _attached = true;
  static const _slack = 48.0;

  @override
  void didUpdateWidget(ReevTimeline old) {
    super.didUpdateWidget(old);
    if (widget.controller != old.controller) {
      if (old.controller == null) _c.dispose();
      _c = widget.controller ?? ScrollController();
    }
    if (widget.itemCount != old.itemCount && _attached) _stick();
  }

  @override
  void dispose() {
    if (widget.controller == null) _c.dispose();
    super.dispose();
  }

  void _stick() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_c.hasClients) return;
      _c.jumpTo(_c.position.maxScrollExtent);
    });
  }

  void _jumpToLatest() {
    setState(() => _attached = true);
    if (!_c.hasClients) return;
    final motion = context.motion;
    final to = _c.position.maxScrollExtent;
    if (motion.reduceMotion) {
      _c.jumpTo(to);
    } else {
      _c.animateTo(to, duration: motion.base, curve: motion.curve);
    }
  }

  bool _onNotification(ScrollNotification n) {
    if (n.depth != 0) return false;
    final m = n.metrics;
    final userDriven =
        n is ScrollUpdateNotification && n.dragDetails != null ||
        n is UserScrollNotification && n.direction != ScrollDirection.idle;
    final atBottom = m.extentAfter <= _slack;
    if (userDriven && !atBottom && _attached) {
      // The user moved away from the bottom: stop following new content.
      setState(() => _attached = false);
    } else if (atBottom && !_attached && !userDriven) {
      setState(() => _attached = true);
    }
    return false;
  }

  bool _onMetrics(ScrollMetricsNotification n) {
    // Streaming growth of the last row changes extent without itemCount.
    if (_attached && n.metrics.extentAfter > 0.5) _stick();
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final resolved = widget.padding.resolve(Directionality.of(context));
    return Stack(
      children: [
        NotificationListener<ScrollMetricsNotification>(
          onNotification: _onMetrics,
          child: NotificationListener<ScrollNotification>(
            onNotification: _onNotification,
            child: CustomScrollView(
              controller: _c,
              slivers: [
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(
                    resolved.left,
                    resolved.top + widget.topPadding,
                    resolved.right,
                    resolved.bottom + widget.bottomPadding,
                  ),
                  sliver: SliverList.separated(
                    itemCount: widget.itemCount,
                    findItemIndexCallback: (key) {
                      if (key is! ValueKey<Object>) return null;
                      for (var i = 0; i < widget.itemCount; i++) {
                        if (widget.idAt(i) == key.value) return i;
                      }
                      return null;
                    },
                    separatorBuilder: (_, _) => SizedBox(height: widget.rowGap),
                    itemBuilder: (c, i) => KeyedSubtree(
                      key: ValueKey<Object>(widget.idAt(i)),
                      child: widget.itemBuilder(c, i),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        PositionedDirectional(
          end: ReevSpacing.s4,
          bottom: ReevSpacing.s4 + widget.bottomPadding,
          child: AnimatedSwitcher(
            duration: context.motion.effective(context.motion.fast),
            child: _attached
                ? const SizedBox.shrink(key: ValueKey('none'))
                : ReevJumpToLatest(
                    key: const ValueKey('pill'),
                    label: widget.jumpToLatestLabel,
                    onPressed: _jumpToLatest,
                  ),
          ),
        ),
      ],
    );
  }
}

/// "Jump to latest" pill: FakeGlass (no blur), 48dp tall, arrow glyph + text.
class ReevJumpToLatest extends StatelessWidget {
  const ReevJumpToLatest({
    super.key,
    required this.label,
    required this.onPressed,
  });
  final String label;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: label,
      onTap: onPressed,
      excludeSemantics: true,

      // Hit area is at least 48dp; the pill keeps its visual size.
      child: ReevPressable(
        onTap: onPressed,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: ReevFakeGlass(
              borderRadius: BorderRadius.circular(context.shape.full),
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s4,
                vertical: ReevSpacing.s3,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(Icons.arrow_downward, size: 18, color: colors.brand),
                  const SizedBox(width: ReevSpacing.s2),
                  Text(
                    label,
                    style: context.typography.base.copyWith(
                      color: colors.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// User message bubble: aligned to the end edge, max 85% width, wraps long
/// text (no truncation at any scale). Per-bubble direction follows the first
/// strong character via [Text.textDirection] = null (inherits) + bidi in the
/// engine; set [textDirection] to force.
class ReevUserBubble extends StatelessWidget {
  const ReevUserBubble({
    super.key,
    required this.text,
    this.attachments,
    this.actions,
    this.textDirection,
    this.fillColor,
    this.borderColor,
  });

  /// Optional restyle (null = the token fill, no border): the old app's
  /// near-black bubble with a thin border.
  final Color? fillColor, borderColor;
  final String text;
  final List<Widget>? attachments;
  final Widget? actions;
  final TextDirection? textDirection;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final w = MediaQuery.sizeOf(context).width;
    return Align(
      alignment: AlignmentDirectional.centerEnd,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: w * 0.85),
        child: Container(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s3,
            vertical: ReevSpacing.s2,
          ),
          decoration: BoxDecoration(
            color: fillColor ?? colors.secondary,
            borderRadius: context.shape.x2lRadius,
            border: borderColor == null ? null : Border.all(color: borderColor!),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              if (attachments != null && attachments!.isNotEmpty) ...[
                Wrap(
                  spacing: ReevSpacing.s1,
                  runSpacing: ReevSpacing.s1,
                  children: attachments!,
                ),
                const SizedBox(height: ReevSpacing.s1),
              ],
              Text(
                text,
                textDirection: textDirection,
                style: context.typography.base.copyWith(
                  color: colors.foreground,
                  // Sent text slightly bolder (matches the reply body).
                  fontWeight: FontWeight.w500,
                ),
              ),
              if (actions != null) actions!,
            ],
          ),
        ),
      ),
    );
  }
}

/// Collapsible reasoning row: muted, streaming indicator while [streaming].
class ReevReasoningRow extends StatefulWidget {
  const ReevReasoningRow({
    super.key,
    required this.label,
    required this.text,
    this.streaming = false,
    this.initiallyExpanded = false,
  });
  final String label;
  final String text;
  final bool streaming;
  final bool initiallyExpanded;
  @override
  State<ReevReasoningRow> createState() => _ReevReasoningRowState();
}

class _ReevReasoningRowState extends State<ReevReasoningRow> {
  late bool _open = widget.initiallyExpanded;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          button: true,
          expanded: _open,
          label: widget.label,
          onTap: () => setState(() => _open = !_open),
          excludeSemantics: true,

          child: InkWell(
            onTap: () => setState(() => _open = !_open),
            borderRadius: context.shape.lgRadius,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                minHeight: ReevSpacing.minTouchTarget,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(
                    _open ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                    color: colors.foregroundSubtle,
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  Flexible(
                    child: Text(
                      widget.label,
                      style: typography.base.copyWith(
                        color: reevLegibleText(
                          colors.foregroundSubtle,
                          colors.background,
                          colors.foreground,
                        ),
                      ),
                    ),
                  ),
                  if (widget.streaming) ...[
                    const SizedBox(width: ReevSpacing.s2),
                    const ReevWorkingDot(),
                  ],
                ],
              ),
            ),
          ),
        ),
        if (_open)
          Padding(
            padding: const EdgeInsetsDirectional.only(
              start: ReevSpacing.s5,
              bottom: ReevSpacing.s2,
            ),
            child: Text(
              widget.text,
              style: typography.base.copyWith(
                color: reevLegibleText(
                  colors.foregroundSubtle,
                  colors.background,
                  colors.foreground,
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// Collapsed "worked for N steps" summary for tool-heavy turns. Children are
/// built only when expanded (lazy).
class ReevTurnGroup extends StatefulWidget {
  const ReevTurnGroup({
    super.key,
    required this.summary,
    required this.children,
    this.initiallyExpanded = false,
  });
  final String summary;
  final List<Widget> children;
  final bool initiallyExpanded;
  @override
  State<ReevTurnGroup> createState() => _ReevTurnGroupState();
}

class _ReevTurnGroupState extends State<ReevTurnGroup> {
  late bool _open = widget.initiallyExpanded;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          button: true,
          expanded: _open,
          label: widget.summary,
          onTap: () => setState(() => _open = !_open),
          excludeSemantics: true,

          child: InkWell(
            onTap: () => setState(() => _open = !_open),
            borderRadius: context.shape.lgRadius,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                minHeight: ReevSpacing.minTouchTarget,
              ),
              child: Row(
                children: [
                  Icon(
                    _open ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                    color: colors.foregroundSubtle,
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  Expanded(
                    child: Text(
                      widget.summary,
                      style: context.typography.base.copyWith(
                        color: reevLegibleText(
                          colors.foregroundSubtle,
                          colors.background,
                          colors.foreground,
                        ),
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        if (_open)
          for (final c in widget.children)
            Padding(
              padding: const EdgeInsets.only(top: ReevSpacing.s2),
              child: c,
            ),
      ],
    );
  }
}
