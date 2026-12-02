import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/timeline_frames.dart';
import '../../logic/timeline_geometry.dart';
import '../../logic/timeline_holes.dart';
import 'lucide_icons.dart';
import 'station_rows.dart';
import 'svg_path.dart';

/// A fill's frame and head (WorkflowTimelineFills).
///
/// Head: a 24px row that exists only on timelines with fills; the pen (12px)
/// aligns with the first new lamp's x, the hole's name is caption, medium,
/// subtle, truncated at 300px. No fill, no line under it. Tapping opens the
/// side panel at the fill's title. Heads carry the hover/focus delegation:
/// the timeline reads pointer and keyboard focus only from here (and from
/// the pen marks inside station heads); stations and pills light nothing.
///
/// Frame: the bounding box path from timelineFrames, drawn as one stroke
/// (pathLength 1). While its head is hovered/focused the dash offset walks
/// 1 → 0 (drawn in one stroke, 420ms); on leave the whole line fades out in
/// 160ms. During the fresh two seconds it draws itself once on mount. Head
/// rows cut gaps into the frame's top edge (the legend), so the head sits on
/// the frame whatever the background is. At most one frame is lit: nested
/// fills do not stack.
///
/// INFERRED: the wf-fill-frame / wf-fill-frame-fresh CSS is not in the
/// export; the frame reads as a 1px foreground-subtlest stroke. The
/// self-draw uses the same 420ms the draw-on transition names.

/// One frame's draw/fade animation state.
class _FrameAnim {
  _FrameAnim(TickerProvider vsync, {required bool startDrawn})
      : draw = AnimationController(
          vsync: vsync,
          duration: const Duration(milliseconds: 420),
          value: startDrawn ? 1 : 0,
        );

  /// 0 → 1 draws the stroke (dash offset 1 → 0). The frame then PERSISTS:
  /// the original's wf-fill-frame has no "gone" state, only fresh (draw-on)
  /// and on (hover/focus) variants.
  final AnimationController draw;

  void dispose() {
    draw.dispose();
  }
}

class WorkflowTimelineFills extends StatefulWidget {
  const WorkflowTimelineFills({
    super.key,
    required this.fills,
    required this.frames,
    required this.active,
    required this.fresh,
    required this.height,
    required this.width,
    required this.inset,
    this.onOpenFill,
    this.onActiveChange,
  });

  final List<TimelineFill> fills;

  /// One frame per fill (headed and phase-less alike; timelineFrames).
  final List<TimelineFrame> frames;

  /// The frame to light: the pointer is over its head, or keyboard focus is.
  final String? active;

  /// Fills within their fresh two seconds (useFreshFills); the composition
  /// owns the clock and shares the set with the station row's landing.
  final Set<String> fresh;
  final double height;
  final double width;
  final double inset;
  final void Function(TimelineFill)? onOpenFill;

  /// Head hover/focus reports, for the root's delegation.
  final void Function(String? holeId)? onActiveChange;

  @override
  State<WorkflowTimelineFills> createState() => _WorkflowTimelineFillsState();
}

class _WorkflowTimelineFillsState extends State<WorkflowTimelineFills>
    with TickerProviderStateMixin {
  final Map<String, _FrameAnim> _anims = {};
  final Map<int, double> _rowWidths = {};
  int _measureTick = 0;

  @override
  void initState() {
    super.initState();
    _syncAnims();
  }

  @override
  void didUpdateWidget(WorkflowTimelineFills old) {
    super.didUpdateWidget(old);
    _syncAnims();
  }


  bool _lit(String holeId) =>
      widget.fresh.contains(holeId) || widget.active == holeId;

  void _syncAnims() {
    final live = {for (final f in widget.frames) f.holeId};
    for (final key in _anims.keys.toList()) {
      if (!live.contains(key)) {
        _anims.remove(key)?.dispose();
      }
    }
    for (final frame in widget.frames) {
      final lit = _lit(frame.holeId);
      final anim = _anims.putIfAbsent(
          frame.holeId, () => _FrameAnim(this, startDrawn: !lit));
      // A lit (fresh or hovered) frame draws itself on once; an unlit frame
      // keeps whatever draw state it reached (the frame persists).
      if (lit &&
          anim.draw.value < 1 &&
          anim.draw.status != AnimationStatus.forward) {
        anim.draw.forward();
      }
    }
  }

  @override
  void dispose() {
    for (final a in _anims.values) {
      a.dispose();
    }
    super.dispose();
  }

  double _rowLeft(int from) => stationX(from, widget.inset) + markX - 6;

  @override
  Widget build(BuildContext context) {
    if (widget.frames.isEmpty && widget.fills.isEmpty) {
      return const SizedBox.shrink();
    }
    final s = PaneStrings.of(context);
    final c = context.colors;
    // The model is ordered by `from`, outer first on ties, so same-start
    // heads line up in one row in the same order.
    final headRows = <int, List<TimelineFill>>{};
    for (final fill in widget.fills) {
      (headRows[fill.from] ??= []).add(fill);
    }
    final gaps = legendGaps([
      for (final from in headRows.keys)
        (left: _rowLeft(from), width: _rowWidths[from] ?? 0),
    ]);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        // Frames under everything: lamps and rails draw over their edges.
        Positioned.fill(
          child: IgnorePointer(
            child: AnimatedBuilder(
              animation: Listenable.merge([
                for (final a in _anims.values) a.draw,
              ]),
              builder: (context, _) => CustomPaint(
                painter: _FillFramesPainter(
                  frames: widget.frames,
                  paths: {
                    for (final f in widget.frames)
                      f.holeId: parseSvgPath(framePath(f.box)),
                  },
                  progress: {
                    for (final f in widget.frames)
                      f.holeId: _anims[f.holeId]?.draw.value ?? 1,
                  },
                  colors: {
                    for (final f in widget.frames)
                      f.holeId: widget.fresh.contains(f.holeId)
                          ? c.warning
                          : widget.active == f.holeId
                              ? c.foreground
                              : c.foregroundSubtlest,
                  },
                  gaps: gaps,
                  headRow: headRow,
                  color: c.foregroundSubtlest,
                ),
              ),
            ),
          ),
        ),
        for (final from in headRows.keys)
          Positioned(
            left: _rowLeft(from),
            top: 0,
            height: headRow,
            child: _MeasureSize(
              onChange: (w) {
                if ((_rowWidths[from] ?? -1) != w) {
                  _rowWidths[from] = w;
                  // Repaint the frames with the new legend gap, after layout.
                  final tick = ++_measureTick;
                  WidgetsBinding.instance.addPostFrameCallback((_) {
                    if (mounted && tick == _measureTick) setState(() {});
                  });
                }
              },
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  for (final fill in headRows[from]!) ...[
                    _FillHead(
                      fill: fill,
                      fresh: widget.fresh.contains(fill.holeId),
                      on: widget.active == fill.holeId,
                      strings: s,
                      onOpen: widget.onOpenFill == null
                          ? null
                          : () => widget.onOpenFill!(fill),
                      onActiveChange: widget.onActiveChange,
                    ),
                    const SizedBox(width: 12),
                  ],
                ],
              ),
            ),
          ),
      ],
    );
  }
}

class _FillHead extends StatelessWidget {
  const _FillHead({
    required this.fill,
    required this.fresh,
    required this.on,
    required this.strings,
    required this.onOpen,
    required this.onActiveChange,
  });

  final TimelineFill fill;
  final bool fresh;
  final bool on;
  final PaneStrings strings;
  final VoidCallback? onOpen;
  final void Function(String? holeId)? onActiveChange;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final time = fill.filledAt == null
        ? null
        : TimeOfDay.fromDateTime(
                DateTime.fromMillisecondsSinceEpoch(fill.filledAt!).toLocal())
            .format(context);
    final title = time == null
        ? strings.tf('chatToolCallWorkflowHoleHeadTitleUntimed',
            {'name': fill.name})
        : strings.tf('chatToolCallWorkflowHoleHeadTitle',
            {'name': fill.name, 'time': time});
    final color = fresh
        ? c.warning
        : on
            ? c.foreground
            : c.foregroundSubtle;
    final body = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        LucideIcon(LucideGlyph.pen, size: 12, color: color),
        const SizedBox(width: 6),
        ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 300),
          child: Text(
            fill.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: type.caption.copyWith(
                fontWeight: FontWeight.w500, color: color),
          ),
        ),
      ],
    );
    Widget head = Tooltip(message: title, child: body);
    if (onOpen != null) {
      head = InkWell(
        borderRadius: BorderRadius.circular(6),
        onTap: onOpen,
        onFocusChange: (f) => onActiveChange?.call(f ? fill.holeId : null),
        child: head,
      );
    }
    return MouseRegion(
      onEnter: (_) => onActiveChange?.call(fill.holeId),
      onExit: (_) => onActiveChange?.call(null),
      child: LandAnimation(
        active: fresh,
        child: head,
      ),
    );
  }
}

/// Reports its child's width after layout (the legend gap must know how wide
/// each head row is). A GlobalKey + post-frame read keeps this in pure
/// widgets.
class _MeasureSize extends StatefulWidget {
  const _MeasureSize({required this.onChange, required this.child});

  final void Function(double width) onChange;
  final Widget child;

  @override
  State<_MeasureSize> createState() => _MeasureSizeState();
}

class _MeasureSizeState extends State<_MeasureSize> {
  final GlobalKey _key = GlobalKey();
  double _last = -1;

  @override
  Widget build(BuildContext context) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final w = _key.currentContext?.size?.width;
      if (w != null && w != _last) {
        _last = w;
        widget.onChange(w);
      }
    });
    return SizedBox(key: _key, child: widget.child);
  }
}

class _FillFramesPainter extends CustomPainter {
  _FillFramesPainter({
    required this.frames,
    required this.paths,
    required this.progress,
    required this.colors,
    required this.gaps,
    required this.headRow,
    required this.color,
  });

  final List<TimelineFrame> frames;
  final Map<String, Path> paths;

  /// Draw progress (0..1): the path fraction drawn so far.
  final Map<String, double> progress;

  /// Per-frame stroke color: fresh (warning), on (foreground), or the base.
  final Map<String, Color> colors;
  final List<({double x, double width})> gaps;
  final double headRow;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    if (gaps.isNotEmpty) {
      canvas.saveLayer(Offset.zero & size, Paint());
    }
    for (final frame in frames) {
      final p = progress[frame.holeId] ?? 0;
      if (p <= 0) continue;
      final path = paths[frame.holeId];
      if (path == null) continue;
      final paint = Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..color = (colors[frame.holeId] ?? color);
      // One stroke: dash offset walks in as the draw progresses.
      final dashed = _dashProgress(path, p);
      canvas.drawPath(dashed, paint);
    }
    if (gaps.isNotEmpty) {
      final erase = Paint()..blendMode = BlendMode.dstOut;
      for (final gap in gaps) {
        canvas.drawRect(
            Rect.fromLTWH(gap.x, 0, gap.width, headRow), erase);
      }
      canvas.restore();
    }
  }

  /// The first [p] fraction of the path (metric length), drawn solid; the
  /// rest is not drawn. Matches pathLength=1 + dashoffset walking to 0.
  static Path _dashProgress(Path path, double p) {
    final out = Path();
    for (final metric in path.computeMetrics()) {
      final target = metric.length * p;
      if (target > 0) {
        out.addPath(metric.extractPath(0, target), Offset.zero);
      }
    }
    return out;
  }

  @override
  bool shouldRepaint(_FillFramesPainter old) => true;
}
