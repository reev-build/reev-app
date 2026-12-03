import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

/// 12345 -> 12.3K, 200000 -> 200K, 1500000 -> 1.5M (formatCompactTokenNumber).
String compactTokens(int n) {
  String f(double v, String u) {
    final r = v >= 100 ? v.round().toString() : v.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');
    return '$r$u';
  }

  if (n >= 1000000) return f(n / 1000000, 'M');
  if (n >= 1000) return f(n / 1000, 'K');
  return '$n';
}

/// Context window indicator: a ring (used / size) in the toolbar; tap opens
/// the same summary the original shows ("12.3K/200K (6.2%)", title and
/// description). Hidden without usage, like the original.
class ComposerContextUsage extends StatelessWidget {
  const ComposerContextUsage({
    super.key,
    required this.usage,
    required this.title,
    required this.description,
    required this.semanticLabel,
    this.showEmpty = false,
  });
  final TaskUsage? usage;

  /// Old-app toolbar draws the ring in every frame: with no usage it is a dim,
  /// empty, inert ring (no arc, no menu, no invented number).
  final bool showEmpty;
  final String title, description;

  /// Whole localized sentence, e.g. "Context usage 12.3K of 200K".
  final String Function(String used, int total) semanticLabel;

  @override
  Widget build(BuildContext context) {
    final u = usage;
    if (u == null || u.size <= 0) {
      if (!showEmpty) return const SizedBox.shrink();
      return ExcludeSemantics(
        child: SizedBox(
          key: const ValueKey('context-usage-empty'),
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: CustomPaint(
              size: const Size.square(18),
              painter: _Ring(
                  fraction: 0,
                  track: context.colors.border,
                  color: context.colors.foregroundSubtle),
            ),
          ),
        ),
      );
    }
    final colors = context.colors;
    final pct = u.fraction;
    final used = compactTokens(u.used), total = compactTokens(u.size);
    final pctText = '${(pct * 100).toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '')}%';
    final tone = pct >= 0.9 ? colors.destructive : colors.foregroundSubtle;
    return PopupMenuButton<void>(
      tooltip: semanticLabel(used, u.size),
      padding: EdgeInsets.zero,
      color: const Color(0x00000000),
      elevation: 0,
      constraints: const BoxConstraints(minWidth: 240, maxWidth: 300),
      itemBuilder: (_) => [_UsageEntry(title: title, description: description, summary: '$used/$total ($pctText)', fraction: pct)],
      child: Semantics(
        button: true,
        label: semanticLabel(used, u.size),
        excludeSemantics: true,
        child: SizedBox(
          key: const ValueKey('context-usage'),
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: CustomPaint(
              size: const Size.square(18),
              painter: _Ring(fraction: pct, track: colors.border, color: tone),
            ),
          ),
        ),
      ),
    );
  }
}

class _Ring extends CustomPainter {
  _Ring({required this.fraction, required this.track, required this.color});
  final double fraction;
  final Color track, color;
  @override
  void paint(Canvas c, Size s) {
    final p = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.5
      ..strokeCap = StrokeCap.round;
    final r = Rect.fromLTWH(1.25, 1.25, s.width - 2.5, s.height - 2.5);
    c.drawArc(r, 0, math.pi * 2, false, p..color = track);
    if (fraction > 0) c.drawArc(r, -math.pi / 2, math.pi * 2 * fraction, false, p..color = color);
  }

  @override
  bool shouldRepaint(_Ring o) => o.fraction != fraction || o.color != color || o.track != track;
}

class _UsageEntry extends PopupMenuEntry<void> {
  const _UsageEntry({required this.title, required this.description, required this.summary, required this.fraction});
  final String title, description, summary;
  final double fraction;
  @override
  double get height => 120;
  @override
  bool represents(void value) => false;
  @override
  State<_UsageEntry> createState() => _UsageEntryState();
}

class _UsageEntryState extends State<_UsageEntry> {
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return ReevFakeGlass(
      borderRadius: context.shape.x3lRadius,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.title, style: type.base.copyWith(color: colors.foreground, fontWeight: FontWeight.w600)),
          const SizedBox(height: ReevSpacing.s2),
          Text(widget.summary,
              textDirection: TextDirection.ltr, style: type.base.copyWith(color: colors.foreground)),
          const SizedBox(height: ReevSpacing.s2),
          ClipRRect(
            borderRadius: context.shape.fullRadius,
            child: LinearProgressIndicator(
              value: widget.fraction,
              minHeight: 6,
              color: colors.brand,
              backgroundColor: colors.border,
            ),
          ),
          const SizedBox(height: ReevSpacing.s2),
          Text(widget.description, style: type.sm.copyWith(color: colors.foregroundSubtle)),
        ],
      ),
    );
  }
}
