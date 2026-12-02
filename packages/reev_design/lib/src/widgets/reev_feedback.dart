import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';

/// Linear progress. [value] null = indeterminate. Under reduced motion the
/// indeterminate bar is a static partial bar (no looping animation).
class ReevProgress extends StatelessWidget {
  const ReevProgress({super.key, this.value, this.semanticLabel});
  final double? value;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final reduce = context.motion.reduceMotion;
    final track = ClipRRect(
      borderRadius: BorderRadius.circular(context.shape.full),
      child: SizedBox(
        height: 4,
        child: (value == null && reduce)
            ? FractionallySizedBox(
                alignment: AlignmentDirectional.centerStart,
                widthFactor: 0.35,
                child: ColoredBox(color: colors.brand),
              )
            : LinearProgressIndicator(
                value: value?.clamp(0, 1).toDouble(),
                backgroundColor: colors.border,
                color: colors.brand,
                minHeight: 4,
              ),
      ),
    );
    return Semantics(
      label: semanticLabel,
      value: value == null ? null : '${(value! * 100).round()}%',
      child: track,
    );
  }
}

/// "Working" dot: pulsing status dot beside running tasks. Static when
/// animations are disabled.
class ReevWorkingDot extends StatefulWidget {
  const ReevWorkingDot({super.key, this.size = 8});
  final double size;
  @override
  State<ReevWorkingDot> createState() => _ReevWorkingDotState();
}

class _ReevWorkingDotState extends State<ReevWorkingDot>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: ReevMotion.pulseD,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.stop();
      _c.value = 1;
    } else if (!_c.isAnimating) {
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
    final color = context.colors.brand;
    return ExcludeSemantics(
      child: RepaintBoundary(
        child: FadeTransition(
          opacity: Tween(begin: 0.35, end: 1.0).animate(_c),
          child: Container(
            width: widget.size,
            height: widget.size,
            decoration: BoxDecoration(color: color, shape: BoxShape.circle),
          ),
        ),
      ),
    );
  }
}

/// Skeleton placeholder. No shimmer under reduced motion. Excluded from
/// semantics (screen readers hear the real content when it loads).
class ReevSkeleton extends StatefulWidget {
  const ReevSkeleton({super.key, this.width, this.height = 14, this.radius});
  final double? width;
  final double height;
  final BorderRadius? radius;
  @override
  State<ReevSkeleton> createState() => _ReevSkeletonState();
}

class _ReevSkeletonState extends State<ReevSkeleton>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: ReevMotion.shimmerD,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.stop();
      _c.value = 0.5;
    } else if (!_c.isAnimating) {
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
    final colors = context.colors;
    return ExcludeSemantics(
      child: RepaintBoundary(
        child: AnimatedBuilder(
          animation: _c,
          builder: (_, _) => Container(
            width: widget.width,
            height: widget.height,
            decoration: BoxDecoration(
              color: Color.lerp(colors.border, colors.hover, _c.value),
              borderRadius: widget.radius ?? context.shape.mdRadius,
            ),
          ),
        ),
      ),
    );
  }
}

/// Avatar: image or initials on a deterministic tint. Initials respect
/// Arabic (first grapheme of the first two words).
class ReevAvatar extends StatelessWidget {
  const ReevAvatar({super.key, required this.name, this.image, this.size = 40});
  final String name;
  final ImageProvider? image;
  final double size;

  static String initials(String name) {
    final words = name
        .trim()
        .split(RegExp(r'\s+'))
        .where((w) => w.isNotEmpty)
        .toList();
    if (words.isEmpty) return '?';
    String first(String w) => String.fromCharCodes(w.runes.take(1));
    final a = first(words.first);
    final b = words.length > 1 ? first(words[1]) : '';
    return (a + b).toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final domain = context.domainColors;
    final tints = [
      domain.fileNode,
      domain.skillNode,
      domain.commandNode,
      domain.subagentNode,
      domain.sessionNode,
      domain.pluginNode,
    ];
    final fgs = [
      domain.fileNodeForeground,
      domain.skillNodeForeground,
      domain.commandNodeForeground,
      domain.subagentNodeForeground,
      domain.sessionNodeForeground,
      domain.pluginNodeForeground,
    ];
    final i = name.runes.fold<int>(0, (a, r) => a + r) % tints.length;
    return Semantics(
      label: name,
      image: true,
      child: Container(
        width: size,
        height: size,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: tints[i],
          shape: BoxShape.circle,
          border: Border.all(color: colors.border),
          image: image == null
              ? null
              : DecorationImage(image: image!, fit: BoxFit.cover),
        ),
        child: image != null
            ? null
            : ExcludeSemantics(
                child: Text(
                  initials(name),
                  textScaler: TextScaler.noScaling,
                  style: context.typography.base.copyWith(
                    fontSize: size * 0.4,
                    color: fgs[i],
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
      ),
    );
  }
}

/// Empty state: icon, title, optional body and action. Centered, scrolls if
/// the text scale makes it taller than its parent.
class ReevEmptyState extends StatelessWidget {
  const ReevEmptyState({
    super.key,
    required this.icon,
    required this.title,
    this.body,
    this.action,
    this.illustration,
  });
  final IconData icon;

  /// Custom artwork (for example the breathing ReevPanda). Replaces the icon.
  final Widget? illustration;
  final String title;
  final String? body;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return LayoutBuilder(
      builder: (context, c) => SingleChildScrollView(
        child: ConstrainedBox(
          constraints: BoxConstraints(
            minHeight: c.hasBoundedHeight ? c.maxHeight : 0,
            minWidth: c.maxWidth,
          ),
          child: Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                illustration ??
                    Icon(icon, size: 40, color: colors.foregroundSubtle),
                SizedBox(
                  height: illustration == null
                      ? ReevSpacing.s3
                      : ReevSpacing.s6,
                ),
                Text(
                  title,
                  textAlign: TextAlign.center,
                  style: typography.lg.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                if (body != null) ...[
                  const SizedBox(height: ReevSpacing.s2),
                  Text(
                    body!,
                    textAlign: TextAlign.center,
                    style: typography.base.copyWith(
                      color: reevLegibleText(
                        colors.foregroundSubtle,
                        colors.background,
                        colors.foreground,
                      ),
                    ),
                  ),
                ],
                if (action != null) ...[
                  const SizedBox(height: ReevSpacing.s4),
                  action!,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

enum ReevBannerKind { info, warning, destructive, progress }

/// Inline banner. Kind is carried by icon + surface tint + text.
class ReevBanner extends StatelessWidget {
  const ReevBanner({
    super.key,
    required this.kind,
    required this.message,
    this.title,
    this.action,
    this.onDismiss,
    this.dismissTooltip,
  }) : assert(
         onDismiss == null || dismissTooltip != null,
         'a dismissible banner needs a localized dismissTooltip',
       );
  final ReevBannerKind kind;
  final String message;
  final String? title;
  final Widget? action;

  /// When set (engine payload banner.dismissible), a close button renders at
  /// the banner's end edge. [dismissTooltip] carries the localized tooltip
  /// (ScreensL10n); no English default ships into an Arabic UI.
  final VoidCallback? onDismiss;
  final String? dismissTooltip;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final (Color bg, Color fg, IconData icon) = switch (kind) {
      ReevBannerKind.info => (
        colors.interactionAskSurface,
        colors.interactionAskForeground,
        Icons.info_outline,
      ),
      ReevBannerKind.warning => (
        colors.warningSurface,
        colors.warningSurfaceForeground,
        Icons.warning_amber_rounded,
      ),
      ReevBannerKind.destructive => (
        colors.destructiveSurface,
        colors.destructiveSurfaceForeground,
        Icons.error_outline,
      ),
      ReevBannerKind.progress => (
        colors.progressSurface,
        colors.progressSurfaceForeground,
        Icons.sync,
      ),
    };
    return Semantics(
      container: true,
      liveRegion: kind == ReevBannerKind.destructive,
      child: Container(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: fg.withValues(alpha: 0.25)),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Icon(icon, size: 20, color: fg),
            const SizedBox(width: ReevSpacing.s2),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (title != null)
                    Text(
                      title!,
                      style: typography.base.copyWith(
                        color: fg,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  Text(message, style: typography.base.copyWith(color: fg)),
                  if (action != null) ...[
                    const SizedBox(height: ReevSpacing.s2),
                    action!,
                  ],
                ],
              ),
            ),
            if (onDismiss != null)
              IconButton(
                tooltip: dismissTooltip,
                constraints: const BoxConstraints(
                  minWidth: ReevSpacing.minTouchTarget,
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                icon: Icon(Icons.close_rounded, size: 18, color: fg),
                onPressed: onDismiss,
              ),
          ],
        ),
      ),
    );
  }
}

/// Slim banner shown above content when the app is offline: cached data may
/// be stale and actions are deferred. Directional; icon + text, never color
/// alone.
class ReevOfflineBanner extends StatelessWidget {
  const ReevOfflineBanner({
    super.key,
    required this.label,
    this.onReconnect,
    this.reconnectLabel,
  }) : assert(
         onReconnect == null || reconnectLabel != null,
         'a reconnect action needs a localized reconnectLabel',
       );

  /// Reconnect action (ScreensL10n). Placed UNDER the message, never beside
  /// it, so long Arabic text keeps the full width.
  final VoidCallback? onReconnect;
  final String? reconnectLabel;

  /// Banner text (ScreensL10n.screensOffline). No default: an English
  /// string must not ship into an Arabic UI by omission.
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Container(
      width: double.infinity,
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s4,
        vertical: ReevSpacing.s2,
      ),
      color: colors.warning.withValues(alpha: 0.12),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // The light-theme warning token is only about 2.5:1 on this 12%
          // fill; correct the icon to WCAG non-text 3:1.
          Icon(
            Icons.cloud_off_outlined,
            size: 16,
            color: reevLegibleOn(
              colors.warning,
              Color.lerp(colors.background, colors.warning, 0.12)!,
              colors.foreground,
              min: 3.0,
            ),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  label,
                  style: typography.caption.copyWith(color: colors.foreground),
                ),
                if (onReconnect != null)
                  ReevButton(
                    label: reconnectLabel!,
                    variant: ReevButtonVariant.ghost,
                    onPressed: onReconnect,
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
