import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/status_dots.dart';
import '../../logic/stream_chevrons.dart';
import '../../logic/fill_growth.dart';
import '../../logic/timeline_geometry.dart';
import '../../logic/timeline_holes.dart';
import '../../logic/march_light.dart' as logic_march;
import '../../logic/timeline_ledge.dart';
import '../../logic/timeline_model.dart';
import '../../logic/workflow_graph.dart';
import 'march_light.dart';
import 'station_meta.dart';
import 'status_lamp.dart';

bool _reducedMotion(BuildContext context) =>
    MediaQuery.maybeDisableAnimationsOf(context) ?? false;

/// One-shot grow/fade used when a station lands: the lamp touches down
/// (`wf-land`) and the rail segment grows out of the previous lamp
/// (`wf-rail-grow`).
///
/// INFERRED: the wf-land / wf-rail-grow keyframes are not in the export. The
/// original comments say "灯落地、轨道段长出" (the lamp lands, the rail grows);
/// this reads them as a 300ms ease-out, the lamp fading in from 2px below,
/// the rail clipping open from the previous station's side. Skipped under
/// reduced motion.
class LandAnimation extends StatefulWidget {
  const LandAnimation({super.key, required this.active, required this.child})
      : growWidth = null;

  /// Rail variant: reveal [growWidth] horizontally, anchored to the leading
  /// edge in the reading direction (the previous station's side).
  const LandAnimation.grow({
    super.key,
    required this.active,
    required double width,
    required this.child,
  }) : growWidth = width;

  final bool active;
  final double? growWidth;
  final Widget child;

  @override
  State<LandAnimation> createState() => _LandAnimationState();
}

class _LandAnimationState extends State<LandAnimation>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 300),
  );
  late final Animation<double> _t =
      CurvedAnimation(parent: _c, curve: Curves.easeOutCubic);

  @override
  void initState() {
    super.initState();
    if (widget.active) {
      _c.forward();
    } else {
      _c.value = 1;
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_reducedMotion(context)) _c.value = 1;
  }

  @override
  void didUpdateWidget(LandAnimation old) {
    super.didUpdateWidget(old);
    if (!old.active && widget.active && !_reducedMotion(context)) {
      _c.forward(from: 0);
    } else if (!widget.active) {
      _c.value = 1;
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!widget.active || _reducedMotion(context)) return widget.child;
    final growWidth = widget.growWidth;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return AnimatedBuilder(
      animation: _t,
      child: widget.child,
      builder: (context, child) {
        if (growWidth != null) {
          return ClipRect(
            child: Align(
              alignment: rtl ? Alignment.centerRight : Alignment.centerLeft,
              widthFactor: _t.value,
              child: SizedBox(width: growWidth, child: child),
            ),
          );
        }
        return Opacity(
          opacity: _t.value,
          child: Transform.translate(
            offset: Offset(0, 2 * (1 - _t.value)),
            child: child,
          ),
        );
      },
    );
  }
}

/// Paints one DOM rail segment: a 1px line in foreground-subtlest, dashed
/// when it touches an open/waiting hole, with a centre gap for stream rails.
///
/// INFERRED: CSS border-dashed dash/gap lengths are browser-chosen in the
/// original; 4 on / 3 off reads closest at 1px.
class DomRailPainter extends CustomPainter {
  DomRailPainter({
    required this.color,
    this.dashed = false,
    this.streamGap,
    this.fadeTowardEnd = false,
    this.textDirection = TextDirection.ltr,
  });

  final Color color;
  final bool dashed;

  /// Centre gap width for stream rails (the chevrons sit in it).
  final double? streamGap;

  /// Tail stub: fade the line out toward the end away from the lamp.
  ///
  /// INFERRED: the export has the wf-tail-stub class but not its mask; the
  /// original comment says the stub fades out.
  final bool fadeTowardEnd;
  final TextDirection textDirection;

  static const double _dash = 4;
  static const double _gap = 3;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeWidth = 1;
    if (fadeTowardEnd) {
      final rtl = textDirection == TextDirection.rtl;
      paint.shader = LinearGradient(
        begin: rtl ? Alignment.centerRight : Alignment.centerLeft,
        end: rtl ? Alignment.centerLeft : Alignment.centerRight,
        colors: [color, color.withValues(alpha: 0)],
      ).createShader(Offset.zero & size);
    }
    final y = size.height / 2;
    if (streamGap != null) {
      final mid = size.width / 2;
      _line(canvas, paint, 0, mid - streamGap! / 2, y);
      _line(canvas, paint, mid + streamGap! / 2, size.width, y);
      return;
    }
    if (dashed) {
      var x = 0.0;
      while (x < size.width) {
        final x2 = x + _dash > size.width ? size.width : x + _dash;
        _line(canvas, paint, x, x2, y);
        x += _dash + _gap;
      }
      return;
    }
    _line(canvas, paint, 0, size.width, y);
  }

  void _line(Canvas canvas, Paint paint, double x1, double x2, double y) {
    if (x2 > x1) canvas.drawLine(Offset(x1, y), Offset(x2, y), paint);
  }

  @override
  bool shouldRepaint(DomRailPainter old) =>
      old.color != color ||
      old.dashed != dashed ||
      old.streamGap != streamGap ||
      old.fadeTowardEnd != fadeTowardEnd ||
      old.textDirection != textDirection;
}

/// The DOM rail segment of the station row (WorkflowStationRow): 1px
/// foreground-subtlest, flex-1 with min-width 12 (stream: 42), margins
/// left 10 / right -6. Dashed when it touches an open hole, a static march
/// light toward the lamp on marching edges (`wf-rail-march::after`; the
/// gradient stops are INFERRED, read as "渐亮 toward the lamp"), and a centre
/// gap with chevrons on stream rails, which never carry a march light.
class StationRailSegment extends StatelessWidget {
  const StationRailSegment({super.key, this.rail, this.landing = false});

  final TimelineRail? rail;
  final bool landing;

  @override
  Widget build(BuildContext context) {
    final rail = this.rail;
    final c = context.colors;
    final stream = rail?.kind == TimelineRailKind.stream;
    final march = !stream && rail?.ink == TimelineInk.march;
    if (rail == null) {
      // `invisible`: the segment keeps its space when there is no rail.
      return const SizedBox(height: 8);
    }
    // CSS margins left 10 / right -6: a negative margin is not legal on a
    // Container, so the overhang comes from a Positioned inside a Stack that
    // does not clip.
    return SizedBox(
      height: 8,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final outer = constraints.maxWidth.isFinite
              ? constraints.maxWidth
              : (stream ? 46.0 : 16.0);
          var w = outer - 10 + 6;
          final minW = stream ? 42.0 : 12.0;
          if (w < minW) w = minW;
          final direction = Directionality.of(context);
          Widget line = CustomPaint(
            size: Size(w, 8),
            painter: DomRailPainter(
              color: c.foregroundSubtlest,
              dashed: rail.dashed,
              streamGap: stream ? streamGap : null,
              textDirection: direction,
            ),
          );
          if (landing) {
            line = LandAnimation.grow(active: true, width: w, child: line);
          }
          return Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned(left: 10, top: 0, width: w, height: 8, child: line),
              if (march)
                Positioned(
                  left: 10,
                  top: 0,
                  width: w,
                  height: 8,
                  child: CustomPaint(
                    painter: MarchLightPainter(
                      'M0,4 H$w',
                      logic_march
                          .marchLightSpec((x: 0.0, y: 4.0), (x: w, y: 4.0)),
                      c.warning,
                    ),
                  ),
                ),
              if (stream)
                Positioned(
                  left: 10 +
                      w / 2 -
                      streamChevronBox(StreamDirection.right).width / 2,
                  top: 4 - streamChevronBox(StreamDirection.right).height / 2,
                  child: StreamChevrons(
                    x: w / 2,
                    y: 4,
                    direction: StreamDirection.right,
                    ink: rail.ink,
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

/// The tail stub after the last station: the rail runs another 40px past the
/// last lamp, dashed, and fades out; the script's end is not written yet.
class TimelineTailStubSegment extends StatelessWidget {
  const TimelineTailStubSegment({super.key});

  @override
  Widget build(BuildContext context) {
    return Container(
      height: 8,
      width: tailStubWidth,
      margin: const EdgeInsets.only(left: 10),
      child: CustomPaint(
        painter: DomRailPainter(
          color: context.colors.foregroundSubtlest,
          dashed: true,
          fadeTowardEnd: true,
          textDirection: Directionality.of(context),
        ),
      ),
    );
  }
}

/// The typewriter caret that follows the pen (`wf-caret`): steady while
/// writing, blinking once it catches up with the stream (pen.idle).
///
/// INFERRED: the wf-caret keyframes are not in the export; read as the
/// standard 1060ms step blink.
class TypewriterCaret extends StatefulWidget {
  const TypewriterCaret({super.key, required this.idle});

  final bool idle;

  @override
  State<TypewriterCaret> createState() => _TypewriterCaretState();
}

class _TypewriterCaretState extends State<TypewriterCaret>
    with SingleTickerProviderStateMixin {
  late final AnimationController _blink = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1060),
  );

  @override
  void initState() {
    super.initState();
    if (widget.idle) _blink.repeat();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_reducedMotion(context)) {
      _blink.stop();
      _blink.value = 0;
    }
  }

  @override
  void didUpdateWidget(TypewriterCaret old) {
    super.didUpdateWidget(old);
    if (widget.idle && !_reducedMotion(context)) {
      _blink.repeat();
    } else {
      _blink.stop();
      _blink.value = 0;
    }
  }

  @override
  void dispose() {
    _blink.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final bar = Container(
      width: 1,
      height: 12,
      margin: const EdgeInsets.only(left: 1),
      color: context.colors.foreground,
    );
    if (!widget.idle || _reducedMotion(context)) return bar;
    return AnimatedBuilder(
      animation: _blink,
      child: bar,
      builder: (context, child) =>
          Opacity(opacity: _blink.value < 0.5 ? 1 : 0, child: child),
    );
  }
}

/// Port of StationHead: name + metadata as a backgroundless pill. Without an
/// [onSelect] it is plain content and taps bubble to the host (the digest's
/// whole-card toggle); with one it is its own control.
class StationHead extends StatelessWidget {
  const StationHead({
    super.key,
    required this.station,
    required this.name,
    required this.title,
    this.caret,
    this.onSelect,
  });

  final TimelineStation station;

  /// The display name; in a draft only the characters the pen has written.
  final String name;
  final String title;

  /// The typewriter caret while the pen writes this head; null otherwise.
  final Widget? caret;
  final VoidCallback? onSelect;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final pending =
        station.status == null || station.status == StepRunStatus.pending;
    final hole = station.hole;
    // Children with 8px between them, like the original's gap-2; an empty
    // StationMeta renders no DOM item there, so it earns no gap here either.
    final trailing = <Widget>[
      if (hole?.state == TimelineHoleState.filled)
        HoleFillMark(holeId: hole!.siteId),
      if (hole?.state == TimelineHoleState.waiting)
        HoleWaitingMeta(hole: hole!)
      else if ((station.onLoop && station.rounds > 0) ||
          station.fraction != null)
        StationMeta(station: station),
    ];
    final head = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(
          child: Text.rich(
            TextSpan(children: [
              TextSpan(text: name),
              if (caret != null)
                WidgetSpan(
                  alignment: PlaceholderAlignment.middle,
                  child: caret!,
                ),
            ]),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: type.caption.copyWith(
              fontWeight: FontWeight.w500,
              color: pending ? c.foregroundSubtle : c.foreground,
            ),
          ),
        ),
        for (final w in trailing) ...[const SizedBox(width: 8), w],
      ],
    );
    // No Container-with-alignment here: it would expand to its bounded max
    // and starve the rail segment. SizedBox keeps the head shrink-to-content.
    final box = SizedBox(height: railRow, child: head);
    final titled = Tooltip(message: title, child: box);
    if (onSelect == null) return titled;
    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: onSelect,
      child: titled,
    );
  }
}

/// Port of WorkflowStationRow (no band): station head (lamp + name +
/// metadata) and the rail segment to the next station, one cell per station.
/// Folded stations keep only their rail segment; pill columns never fold
/// (user revision in the original: both sides symmetric).
/// One station's fill-growth slide (`wf-slide`): a 320ms transform from
/// -shift to 0 when a fill grows the timeline (stations with index greater
/// than [FillSlide.after]). The key replays consecutive growths; reduced
/// motion skips the animation like the original's CSS does.
class FillSlideShift extends StatelessWidget {
  const FillSlideShift({super.key, required this.slide, required this.child});

  final FillSlide? slide;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final slide = this.slide;
    if (slide == null || _reducedMotion(context)) return child;
    return TweenAnimationBuilder<double>(
      key: ValueKey(slide.key),
      tween: Tween(begin: -slide.shift, end: 0),
      duration: const Duration(milliseconds: slideMs),
      curve: Curves.easeOutCubic,
      builder: (context, dx, child) =>
          Transform.translate(offset: Offset(dx, 0), child: child),
      child: child,
    );
  }
}

class WorkflowStationRow extends StatelessWidget {
  const WorkflowStationRow({
    super.key,
    required this.stations,
    required this.rails,
    required this.fullNames,
    required this.folded,
    required this.titleOf,
    required this.top,
    required this.width,
    this.draft = false,
    this.penShown = const [],
    this.penIdle = false,
    this.fresh = const {},
    this.slide,
    this.tailStub,
    this.onSelectStation,
  });

  final List<TimelineStation> stations;

  /// Rail between adjacent stations, looked up by [railKey].
  final Map<String, TimelineRail> rails;

  /// Full station names by index; in a draft the pen writes only a prefix.
  final List<String> fullNames;
  final Set<int> folded;
  final String Function(TimelineStation) titleOf;
  final double top;
  final double width;
  final bool draft;

  /// Draft: characters of each name written so far (TypewriterState.shown).
  final List<int> penShown;
  final bool penIdle;

  /// Fill ids just merged into the run: their stations land (`wf-land`).
  final Set<String> fresh;

  /// Fill growth: stations past [FillSlide.after] slide from -shift.
  final FillSlide? slide;

  /// `open` draws a 40px fading dashed stub after the last lamp; `filled`
  /// only reserves the room.
  final TimelineTailStub? tailStub;
  final void Function(TimelineStation)? onSelectStation;

  @override
  Widget build(BuildContext context) {
    final n = stations.length;
    return Positioned(
      left: 0,
      top: top,
      width: width,
      height: railRow,
      child: Row(
        children: [
          for (var i = 0; i < n; i++)
            FillSlideShift(
              slide: slide != null && i > slide!.after ? slide : null,
              child: _StationCell(
                station: stations[i],
                last: i == n - 1,
                rail: rails[railKey(i, i + 1)],
                name: draft
                    ? fullNames[i].substring(
                        0,
                        (i < penShown.length ? penShown[i] : 0)
                            .clamp(0, fullNames[i].length))
                    : fullNames[i],
                caret:
                    draft && i == n - 1 ? TypewriterCaret(idle: penIdle) : null,
                folded: folded.contains(i),
                landing: draft ||
                    (stations[i].fill != null &&
                        fresh.contains(stations[i].fill)),
                tailStub: tailStub,
                title: titleOf(stations[i]),
                onSelect: onSelectStation == null
                    ? null
                    : () => onSelectStation!(stations[i]),
              ),
            ),
        ],
      ),
    );
  }
}

class _StationCell extends StatelessWidget {
  const _StationCell({
    required this.station,
    required this.last,
    required this.rail,
    required this.name,
    required this.caret,
    required this.folded,
    required this.landing,
    required this.tailStub,
    required this.title,
    required this.onSelect,
  });

  final TimelineStation station;
  final bool last;
  final TimelineRail? rail;
  final String name;
  final Widget? caret;
  final bool folded;
  final bool landing;
  final TimelineTailStub? tailStub;
  final String title;
  final VoidCallback? onSelect;

  @override
  Widget build(BuildContext context) {
    final width =
        !last ? stationPitch : stationWidth + (tailStub == null ? 0.0 : 40.0);
    // The rail keeps its min width and grows; the head takes its natural
    // width and shrinks first when space runs out (flex 0 1 auto vs flex 1).
    final reserved = !last
        ? 12.0
        : tailStub == TimelineTailStub.open
            ? 50.0
            : 0.0;
    // Lamp and head fold away; the rail segment stays (the ledge lamp stands
    // in for the station).
    // Ghost stations (neighbours of a fill row's draft line) draw at 40%.
    final face = Opacity(
      opacity: folded ? 0 : (station.ghost ? 0.4 : 1),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12),
            child: LandAnimation(
              active: landing,
              child: StatusLamp(
                spec: stationLamp(station.status, station.hole),
              ),
            ),
          ),
          Flexible(
            child: StationHead(
              station: station,
              name: name,
              title: title,
              caret: caret,
              onSelect: onSelect,
            ),
          ),
        ],
      ),
    );
    return SizedBox(
      width: width,
      height: railRow,
      child: Row(
        children: [
          ConstrainedBox(
            constraints: BoxConstraints(maxWidth: width - reserved),
            child: face,
          ),
          if (!last)
            Expanded(child: StationRailSegment(rail: rail, landing: landing))
          else if (tailStub == TimelineTailStub.open)
            const TimelineTailStubSegment(),
        ],
      ),
    );
  }
}

/// Port of WorkflowTimelineLamps (banded): the lamps stay DOM, absolutely
/// positioned on their own track's row. Draft stations land (`wf-land`).
class WorkflowTimelineLamps extends StatelessWidget {
  const WorkflowTimelineLamps({
    super.key,
    required this.stations,
    required this.layout,
    required this.folded,
    this.draft = false,
    this.slide,
  });

  final List<TimelineStation> stations;
  final TimelineLayout layout;
  final Set<int> folded;
  final bool draft;

  /// Fill growth: lamps past [FillSlide.after] slide from -shift.
  final FillSlide? slide;

  @override
  Widget build(BuildContext context) {
    return Stack(
      clipBehavior: Clip.none,
      children: [
        for (var i = 0; i < stations.length; i++)
          Positioned(
            left: lampX(i, layout.inset) - 5,
            top: layout.rowY[stations[i].track] - 5,
            child: FillSlideShift(
              slide: slide != null && i > slide!.after ? slide : null,
              child: Opacity(
                opacity: folded.contains(i) ? 0 : 1,
                child: LandAnimation(
                  active: draft,
                  child: StatusLamp(
                    spec: stationLamp(stations[i].status, stations[i].hole),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

/// Port of WorkflowStationPlatform (banded): station heads move to the
/// platform row under the tracks; lamps stay on their own rail and a dotted
/// leader (painted in the tracks layer) ties a branch station back to its
/// name. Drafts never have bands, so there is no pen here.
class WorkflowStationPlatform extends StatelessWidget {
  const WorkflowStationPlatform({
    super.key,
    required this.stations,
    required this.layout,
    required this.fullNames,
    required this.folded,
    required this.titleOf,
    this.slide,
    this.onSelectStation,
  });

  final List<TimelineStation> stations;
  final TimelineLayout layout;
  final List<String> fullNames;
  final Set<int> folded;
  final String Function(TimelineStation) titleOf;

  /// Fill growth: platform heads past [FillSlide.after] slide from -shift.
  final FillSlide? slide;
  final void Function(TimelineStation)? onSelectStation;

  @override
  Widget build(BuildContext context) {
    return Stack(
      clipBehavior: Clip.none,
      children: [
        for (var i = 0; i < stations.length; i++)
          Positioned(
            left: stationX(i, layout.inset) + captionX,
            top: layout.capY - platformRow / 2,
            width: stationWidth - captionX,
            height: railRow,
            child: FillSlideShift(
              slide: slide != null && i > slide!.after ? slide : null,
              child: Opacity(
                opacity: folded.contains(i) ? 0 : (stations[i].ghost ? 0.4 : 1),
                child: StationHead(
                  station: stations[i],
                  name: fullNames[i],
                  title: titleOf(stations[i]),
                  onSelect: onSelectStation == null
                      ? null
                      : () => onSelectStation!(stations[i]),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
