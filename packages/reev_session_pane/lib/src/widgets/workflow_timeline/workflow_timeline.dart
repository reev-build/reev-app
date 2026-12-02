import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/fill_growth.dart';
import '../../logic/roster_model.dart';
import '../../logic/fresh_fills.dart';
import '../../logic/timeline_arcs.dart';
import '../../logic/timeline_frames.dart';
import '../../logic/timeline_tracks.dart';
import '../../logic/timeline_geometry.dart';
import '../../logic/timeline_holes.dart';
import '../../logic/timeline_ledge.dart';
import '../../logic/timeline_model.dart';
import '../../logic/typewriter_pen.dart';
import '../../logic/workflow_graph.dart';
import 'agent_pill.dart';
import 'fills.dart';
import 'ledge.dart';
import 'more_row.dart';
import 'rail_painters.dart';
import 'station_rows.dart';

/// Pills land one by one, 30ms apart (the design canvas's value; the "and n
/// more" row queues with them).
const int pillStaggerMs = 30;

/// One station's pill-column height: a roster station over the threshold is
/// five pinned pills plus the "and n more" row, which is a sixth pill row, so
/// a station is never taller than six pills.
double stationHeight(TimelineStation station) {
  final roster = stationRosterOf(station, rosterPinsCard);
  final n = roster == null ? station.pills.length : roster.pinned.length + 1;
  return n == 0 ? 0 : n * pillHeight + (n - 1) * pillGap;
}

/// Overall timeline height (arc lanes + rail row + platform row + tallest
/// pill column). The run digest's outer frame transitions between two of
/// these on expand/collapse, so it must be computable outside the render:
/// the row layout is pure (timeline-geometry). The trailing 8px is the
/// scrollbar's home (6px below the pills, a 2px line, 4px on hover); it
/// overlays the padding at the very bottom and does not change the height.
double timelineHeight(WorkflowTimelineModel model,
    [List<TimelineStation>? stations]) {
  final rows = timelineLayout(model.arcs, model.bands, model.fills.isNotEmpty);
  var tallest = 0.0;
  for (final s in stations ?? model.stations) {
    final h = stationHeight(s);
    if (h > tallest) tallest = h;
  }
  return rows.pillsTop + tallest + 8;
}

/// The horizontal timeline (WorkflowTimeline): one rail, stations on the
/// rail, pills under stations, arcs in the air above. Pure widgets plus
/// painters; no canvas library.
///
/// Wider than the container: it scrolls freely, stations whose lamps leave
/// the viewport fold onto that side's LEDGE (the same lamp, 16px each, on a
/// clean base at the viewport edge); the rail band fades out over 40px beside
/// the ledge while pills fade only at the viewport's real edge; position
/// lives in the 2px scrollbar at the bottom. The camera keeps the running
/// station; while the camera flies its target does not fold (the viewport
/// was measured before the scrollTo, and judging it mid-flight by the stale
/// position is a false positive).
///
/// A draft (model.draft) is written by the PEN: stations reveal in declared
/// order, rail segments grow from the left, lamps land, names write out one
/// character at a time, and the caret follows the pen, blinking once it
/// catches up with the stream. A station the pen has not reached is not on
/// the track yet.
class WorkflowTimeline extends StatefulWidget {
  const WorkflowTimeline({
    super.key,
    required this.model,
    this.onSelectStation,
    this.onOpenMore,
    this.onOpenPill,
    this.onOpenWorkspace,
    this.onOpenFill,
  });

  final WorkflowTimelineModel model;

  /// Tap a station; absent means the head is not a control and taps bubble
  /// to the host (the run digest's whole-card toggle).
  final void Function(TimelineStation)? onSelectStation;

  /// The roster station's "and n more" row: open the run details at this
  /// station. Gated separately from onSelectStation; absent means static.
  final void Function(TimelineStation)? onOpenMore;

  /// Tap a pill (transcript or placeholder); absent means not tappable.
  final void Function(TimelinePill)? onOpenPill;

  /// Tap a script pill: open the run's script transcript at this station.
  final void Function(TimelinePill)? onOpenWorkspace;

  /// Tap a fill's head: open the side panel at the fill's title.
  final void Function(TimelineFill)? onOpenFill;

  @override
  State<WorkflowTimeline> createState() => _WorkflowTimelineState();
}

class _WorkflowTimelineState extends State<WorkflowTimeline> {
  final ScrollController _scroll = ScrollController();
  Timer? _scrollingTimer;
  bool _scrolling = false;
  CameraFlight? _flight;
  int? _lastFocusIndex;
  String? _activeFill;

  // The pen.
  PenState _pen = const PenState(visible: 0, shown: []);
  List<String> _penNames = const [];
  Timer? _penTimer;

  // Fill growth: the previous frame's shape.
  FillSeenShape _seen = (stations: 0, fills: const []);
  FillSlide? _slide;
  int _slideKey = 0;

  // Fresh fills (FILL_FRESH_MS = 2s) live here so the fills layer and the
  // station row share one clock (useFreshFills).
  Set<String> _fresh = {};
  Timer? _freshTimer;

  // Pointer over the card: the scrollbar shows (the original's group-hover).
  bool _hoverCard = false;

  bool get _reducedMotion =>
      MediaQuery.maybeDisableAnimationsOf(context) ?? false;

  bool get _draft => widget.model.draft != null;

  List<String> _fullNames(PaneStrings s) => [
        for (final station in widget.model.stations)
          phaseDisplayName(
              WorkflowPhase(id: station.naming.id, name: station.naming.name),
              (key) => s.tf(key)),
      ];

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_onScroll);
    _seen = (
      stations: widget.model.stations.length,
      fills: [for (final f in widget.model.fills) f.holeId],
    );
    _recomputeFresh();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _drivePen();
  }

  @override
  void didUpdateWidget(WorkflowTimeline old) {
    super.didUpdateWidget(old);
    _drivePen();
    _updateSlide(old.model);
    _recomputeFresh();
    _updateCamera();
  }



  // ---- Pen driver (use-typewriter.ts) ---------------------------------

  void _drivePen() {
    if (!_draft) return;
    final names = _fullNames(PaneStrings.of(context));
    final reduced = _reducedMotion;
    var state = _pen;
    var previous = _penNames;
    // Reconcile + immediate steps run synchronously; timed steps schedule.
    for (var guard = 0; guard < 64; guard++) {
      final next = penNext(state, names, previous, reduced);
      state = next.state;
      switch (next.step) {
        case PenStep.reconciled:
          previous = names;
          continue;
        case PenStep.revealNow:
          state = penRevealTick(state);
          continue;
        case PenStep.write:
          _schedulePen(Duration(milliseconds: penMs), () {
            setState(() {
              _pen = penWriteTick(_pen);
              _drivePen();
            });
          });
          break;
        case PenStep.reveal:
          _schedulePen(Duration(milliseconds: penGapMs), () {
            setState(() {
              _pen = penRevealTick(_pen);
              _drivePen();
            });
          });
          break;
        case PenStep.settled:
          break;
      }
      break;
    }
    if (!identical(state, _pen) || _penNames != names) {
      setState(() {
        _pen = state;
        _penNames = names;
      });
    } else {
      _penNames = names;
    }
    // A revealed station can move the camera (draft focus follows the pen).
    _updateCamera();
  }

  void _schedulePen(Duration delay, VoidCallback tick) {
    _penTimer?.cancel();
    _penTimer = Timer(delay, tick);
  }

  // ---- Fill growth (use-fill-growth.ts) --------------------------------

  void _updateSlide(WorkflowTimelineModel oldModel) {
    final grown = fillGrowth(_seen, widget.model);
    _seen = (
      stations: widget.model.stations.length,
      fills: [for (final f in widget.model.fills) f.holeId],
    );
    if (grown != null) {
      setState(() {
        _slide = FillSlide(
            after: grown.after, shift: grown.shift, key: ++_slideKey);
      });
    }
  }

  // ---- Viewport + camera (use-timeline-viewport.ts) --------------------

  void _onScroll() {
    final left = _scroll.hasClients ? _scroll.position.pixels : 0.0;
    _flight = flightAfterScroll(_flight, left);
    _scrollingTimer?.cancel();
    _scrollingTimer = Timer(const Duration(milliseconds: 800), () {
      if (mounted) setState(() => _scrolling = false);
    });
    if (mounted) {
      setState(() {
        _scrolling = true;
      });
    }
  }

  /// The camera: wider than the container, the focus station scrolls into
  /// view; once the user scrolls themselves it does not grab back (it
  /// re-anchors only when the focus station changes). In a run the focus is
  /// the running station (centred); in a draft it follows the pen, the
  /// newest revealed station hugging the right edge.
  void _updateCamera() {
    final n = _visibleStationCount();
    final focusIndex = _draft ? (n > 0 ? n - 1 : null) : widget.model.runningIndex;
    if (focusIndex == null || focusIndex == _lastFocusIndex) return;
    _lastFocusIndex = focusIndex;
    final model = widget.model;
    final inset = timelineLayout(model.arcs, model.bands,
            model.fills.where((f) => f.to < n).isNotEmpty)
        .inset;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) return;
      final position = _scroll.position;
      final clientWidth = position.viewportDimension;
      final scrollWidth = position.maxScrollExtent + clientWidth;
      if (scrollWidth <= clientWidth) return;
      final left = _draft
          ? (stationX(focusIndex, inset) + stationWidth - clientWidth)
              .clamp(0.0, double.infinity)
          : stationCameraLeft(focusIndex, clientWidth, inset);
      final target =
          left.clamp(0.0, position.maxScrollExtent).toDouble();
      final from = position.pixels;
      _flight = (from - target).abs() <= 1
          ? null
          : CameraFlight(index: focusIndex, target: target, from: from);
      _scrollTo(target);
    });
  }

  void _scrollTo(double left) {
    if (!_scroll.hasClients) return;
    if (_reducedMotion) {
      _scroll.jumpTo(left);
    } else {
      // INFERRED duration: DOM smooth scrollTo is UA-timed; 300ms ease reads
      // like the browser default.
      _scroll.animateTo(left,
          duration: const Duration(milliseconds: 300), curve: Curves.easeOut);
    }
  }

  /// A ledge lamp: the camera brings that station back to centre (the same
  /// rule as the running station's camera).
  void _selectFolded(int index) {
    final clientWidth =
        _scroll.hasClients ? _scroll.position.viewportDimension : 0.0;
    final inset = timelineLayout(widget.model.arcs, widget.model.bands,
            widget.model.fills.isNotEmpty)
        .inset;
    _scrollTo(stationCameraLeft(index, clientWidth, inset));
  }

  int _visibleStationCount() =>
      _draft ? _pen.visible : widget.model.stations.length;

  void _recomputeFresh() {
    final now = DateTime.now().millisecondsSinceEpoch;
    _freshTimer?.cancel();
    final input = [
      for (final f in widget.model.fills) (holeId: f.holeId, filledAt: f.filledAt),
    ];
    final next = freshFillsAt(input, now);
    if (next.length != _fresh.length || !next.containsAll(_fresh)) {
      setState(() => _fresh = next);
    }
    final inMs = freshFillsExpireInMs(input, now);
    if (inMs != null) {
      _freshTimer = Timer(Duration(milliseconds: inMs), () {
        if (mounted) setState(() => _fresh = {});
      });
    }
  }

  @override
  void dispose() {
    _freshTimer?.cancel();
    _penTimer?.cancel();
    _scrollingTimer?.cancel();
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final model = widget.model;
    final fullNames = _fullNames(s);
    final n0 = _visibleStationCount();
    if (n0 == 0 && _draft) return const SizedBox.shrink();
    final stations =
        _draft ? model.stations.sublist(0, n0) : model.stations;
    final n = stations.length;
    final rails = _draft
        ? [for (final r in model.rails) if (r.to < n) r]
        : model.rails;
    final fills =
        [for (final f in model.fills) if (f.to < n) f];
    final layout = timelineLayout(model.arcs, model.bands, fills.isNotEmpty);
    final banded = layout.banded;
    final inset = layout.inset;
    final pillsTop = layout.pillsTop;
    final top = layout.rowY[0] - railRow / 2;
    final width = timelineWidth(n, inset: inset, tail: model.tailStub != null);
    final height = timelineHeight(model, stations);
    final frames = timelineFrames(
      columnHeight: (i) => stationHeight(stations[i]),
      fills: fills,
      height: height,
      inset: inset,
      layout: layout,
      parents: model.holeParents ?? const {},
      stations: stations,
      width: width,
    );
    final railByPair = {for (final r in rails) railKey(r.from, r.to): r};
    final penShown = penShownOf(_pen, fullNames, _reducedMotion);
    final penIdle = _pen.idle(fullNames, _reducedMotion);
    var pillOrdinal = 0;
    int nextDelay() => pillStaggerMs * (pillOrdinal++);

    String stationTitleOf(String phaseId) {
      for (final candidate in model.stations) {
        if (candidate.id == phaseId) {
          return phaseDisplayName(
              WorkflowPhase(id: candidate.naming.id, name: candidate.naming.name),
              (key) => s.tf(key));
        }
      }
      return phaseId;
    }

    String stationTitle(TimelineStation station) {
      final name = phaseDisplayName(
          WorkflowPhase(id: station.naming.id, name: station.naming.name),
          (key) => s.tf(key));
      return station.onLoop && station.rounds > 0
          ? '$name · ${s.wfTimelineRounds(station.rounds)}'
          : name;
    }

    Widget renderPill(TimelinePill pill) {
      final label = pill.runtimeName ??
          laneDisplayName(pill.lane,
              (key, {values}) => s.tf(key, {
                    for (final e in (values ?? const {}).entries)
                      e.key: '${e.value}'
                  }));
      final open = widget.onOpenPill != null && pill.slot != null
          ? WorkflowAgentPillOpen(
              label: s.tf('chatToolCallWorkflowTimelineOpenAgent',
                  {'name': label}),
              onOpen: () => widget.onOpenPill!(pill),
            )
          : widget.onOpenWorkspace != null && pill.workspacePhaseId != null
              ? WorkflowAgentPillOpen(
                  label: s.tf('chatToolCallWorkflowTimelineOpenScript',
                      {'phase': stationTitleOf(pill.workspacePhaseId!)}),
                  onOpen: () => widget.onOpenWorkspace!(pill),
                )
              : null;
      return WorkflowAgentPill(
        key: ValueKey(pill.key),
        enterDelayMs: nextDelay(),
        avatarIndex: pill.avatarIndex,
        laneClass: pill.laneClass,
        name: label,
        status: pill.status,
        open: open,
      );
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final clientWidth = constraints.maxWidth;
        final overflow = clientWidth > 0 && width > clientWidth;
        final scrollLeft =
            _scroll.hasClients ? _scroll.position.pixels.clamp(0.0, double.infinity) : 0.0;
        final fold = overflow
            ? foldStations(n, scrollLeft, clientWidth, keep: _flight?.index, inset: inset)
            : noFold;
        final folded = <int>{...fold.left, ...fold.right};
        final mask = overflow
            ? timelineMaskSpec(
                fold,
                pillsTop - 8,
                EdgeOverflow(
                  left: scrollLeft > 0,
                  right: scrollLeft < width - clientWidth - 1,
                ),
              )
            : null;

        // Rebuild the fold-sensitive layers with the fold applied: swap the
        // unfolded copies in `content` via the folded set is not possible
        // after the fact, so the row/lamps/platform rebuild here instead.
        final foldedContent = SizedBox(
          height: height,
          width: width,
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              WorkflowTimelineFills(
                fills: fills,
                frames: frames,
                active: _activeFill,
                fresh: _fresh,
                height: height,
                width: width,
                inset: inset,
                onOpenFill: widget.onOpenFill,
                onActiveChange: (id) => setState(() => _activeFill = id),
              ),
              // Pure paint: never absorb pointers (heads and pills below the
              // full-bleed layers stay tappable).
              if (banded)
                Positioned.fill(
                  child: IgnorePointer(
                    child:
                        CustomPaint(painter: _tracksPainter(context, layout)),
                  ),
                ),
              Positioned.fill(
                child: IgnorePointer(
                  child: CustomPaint(painter: _arcsPainter(context, layout)),
                ),
              ),
              if (banded)
                WorkflowTimelineLamps(
                  draft: _draft,
                  folded: folded,
                  layout: layout,
                  stations: stations,
                ),
              if (banded)
                WorkflowStationPlatform(
                  folded: folded,
                  fullNames: fullNames,
                  layout: layout,
                  stations: stations,
                  titleOf: stationTitle,
                  onSelectStation: widget.onSelectStation,
                )
              else
                WorkflowStationRow(
                  draft: _draft,
                  folded: folded,
                  fresh: _fresh,
                  fullNames: fullNames,
                  penShown: penShown,
                  penIdle: penIdle,
                  rails: railByPair,
                  stations: stations,
                  titleOf: stationTitle,
                  top: top,
                  width: width,
                  tailStub: model.tailStub,
                  onSelectStation: widget.onSelectStation,
                ),
              for (var i = 0; i < n; i++)
                _pillColumn(context, stations[i], i, inset, pillsTop,
                    renderPill, nextDelay),
            ],
          ),
        );

        final scroller = SingleChildScrollView(
          controller: _scroll,
          scrollDirection: Axis.horizontal,
          child: mask == null
              ? foldedContent
              : _BandMask(spec: mask, width: width, child: foldedContent),
        );

        return _ArrowScroll(
          onArrow: (direction) {
            if (!_scroll.hasClients) return;
            final position = _scroll.position;
            if (position.maxScrollExtent <= 0) return;
            _scrollTo((position.pixels + direction * stationPitch)
                .clamp(0.0, position.maxScrollExtent));
          },
          child: MouseRegion(
            onEnter: (_) => setState(() => _hoverCard = true),
            onExit: (_) => setState(() => _hoverCard = false),
            child: Stack(
              children: [
              scroller,
              WorkflowLedge(
                side: LedgeSide.left,
                indexes: fold.left,
                stations: stations,
                rails: railByPair,
                stubWidth: ledgeStubWidth(
                    fold, LedgeSide.left, scrollLeft, clientWidth,
                    inset: inset),
                top: top,
                nameOf: (i) => fullNames[i],
                onSelect: _selectFolded,
              ),
              WorkflowLedge(
                side: LedgeSide.right,
                indexes: fold.right,
                stations: stations,
                rails: railByPair,
                stubWidth: ledgeStubWidth(
                    fold, LedgeSide.right, scrollLeft, clientWidth,
                    inset: inset),
                top: top,
                nameOf: (i) => fullNames[i],
                onSelect: _selectFolded,
              ),
              if (overflow)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: WorkflowTimelineScrollbar(
                    scrollLeft: scrollLeft,
                    clientWidth: clientWidth,
                    scrollWidth: width,
                    scrolling: _scrolling,
                    visible: _hoverCard,
                    onScrollTo: (v) => _scrollTo(v),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }

  Widget _pillColumn(
    BuildContext context,
    TimelineStation station,
    int i,
    double inset,
    double pillsTop,
    Widget Function(TimelinePill) renderPill,
    int Function() nextDelay,
  ) {
    final roster = stationRosterOf(station, rosterPinsCard);
    if (station.pills.isEmpty && roster == null) {
      return const SizedBox.shrink();
    }
    final slide = _slide;
    final slides = slide != null && i > slide.after;
    final column = Opacity(
        opacity: station.ghost ? 0.4 : 1,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (roster == null)
              ...station.pills.map(renderPill)
            else ...[
              ...roster.pinned.map(renderPill),
              WorkflowMoreRow(
                enterDelayMs: nextDelay(),
                more: rosterMore(roster),
                onOpen: widget.onOpenMore == null
                    ? null
                    : () => widget.onOpenMore!(station),
              ),
            ],
          ].intersperse(const SizedBox(height: pillGap)).toList(),
        ),
      );
    return Positioned(
      left: stationX(i, inset),
      top: pillsTop,
      width: stationWidth,
      child: slides ? _Slid(slide: slide, child: column) : column,
    );
  }

  CustomPainter _tracksPainter(BuildContext context, TimelineLayout layout) {
    final c = context.colors;
    final d = context.domainColors;
    // Banded implies no draft, so the model's stations are the full set.
    final pieces = timelineRailPieces(widget.model, layout);
    return TracksPainter(
        pieces, d.workflowTrace, d.workflowTraceStrong, c.warning);
  }

  CustomPainter _arcsPainter(BuildContext context, TimelineLayout layout) {
    final c = context.colors;
    final d = context.domainColors;
    final pieces = timelineArcPieces(
        widget.model.arcs, widget.model.bands, widget.model.stations, layout);
    return ArcsPainter(
        pieces, d.workflowTrace, d.workflowTraceStrong, c.warning);
  }
}

/// Focus/keyboard: with focus on a station head or a ledge lamp, ← → scroll
/// one station (STATION_PITCH). Any primary focus inside the timeline counts:
/// the focusable controls in it are exactly the station heads, ledge lamps,
/// fill heads and pills.
class _ArrowScroll extends StatelessWidget {
  const _ArrowScroll({required this.onArrow, required this.child});

  final void Function(int direction) onArrow;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Focus(
      onKeyEvent: (node, event) {
        if (event is! KeyDownEvent) return KeyEventResult.ignored;
        final left = event.logicalKey == LogicalKeyboardKey.arrowLeft;
        final right = event.logicalKey == LogicalKeyboardKey.arrowRight;
        if (!left && !right) return KeyEventResult.ignored;
        // The original handles arrows only when the key target is a station
        // head or a ledge lamp (target.closest check): arrows aimed anywhere
        // else (a text field, a pill) keep their meaning.
        final focusContext = FocusManager.instance.primaryFocus?.context;
        var inside = false;
        focusContext?.visitAncestorElements((element) {
          if (element.widget is StationHead || element.widget is WorkflowLedge) {
            inside = true;
            return false;
          }
          // Stop at this widget: past it the focus is not the timeline's.
          return element.widget != this;
        });
        if (!inside) return KeyEventResult.ignored;
        onArrow(left ? -1 : 1);
        return KeyEventResult.handled;
      },
      child: child,
    );
  }
}

/// Slide animation for fill growth: stations right of the insertion slide
/// from -shift to their layout position (320ms).
class _Slid extends StatelessWidget {
  const _Slid({required this.slide, required this.child});

  final FillSlide? slide;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final slide = this.slide;
    if (slide == null) return child;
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

/// The scroller's two-band mask: the rail band fades at ledges (fully clear
/// under the ledge, then a 40px ramp), the pill band fades only at the true
/// viewport edge. Painted as dstOut ramps over the child in a saveLayer.
class _BandMask extends SingleChildRenderObjectWidget {
  const _BandMask(
      {required this.spec, required this.width, required super.child});

  final TimelineMaskSpec spec;
  final double width;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _BandMaskBox(spec, width);

  @override
  void updateRenderObject(BuildContext context, _BandMaskBox renderObject) {
    renderObject
      ..spec = spec
      ..width = width;
  }
}

class _BandMaskBox extends RenderProxyBox {
  _BandMaskBox(TimelineMaskSpec spec, double width)
      : _spec = spec,
        _width = width;

  TimelineMaskSpec _spec;
  double _width;

  set spec(TimelineMaskSpec v) {
    if (v != _spec) {
      _spec = v;
      markNeedsPaint();
    }
  }

  set width(double v) {
    if (v != _width) {
      _width = v;
      markNeedsPaint();
    }
  }

  @override
  bool get alwaysNeedsCompositing => true;

  @override
  void paint(PaintingContext context, Offset offset) {
    context.canvas.saveLayer(
        offset & size, Paint()..blendMode = BlendMode.srcOver);
    super.paint(context, offset);
    final w = _width;
    final erase = Paint()..blendMode = BlendMode.dstOut;
    void band(double y0, double y1, double Function(double) alphaAt) {
      const steps = 40;
      for (var k = 0; k < steps; k++) {
        final x0 = w * k / steps;
        final x1 = w * (k + 1) / steps;
        final a = 1 - alphaAt((x0 + x1) / 2);
        if (a <= 0) continue;
        erase.color = const Color(0xFFFFFFFF).withValues(alpha: a);
        context.canvas.drawRect(
            Rect.fromLTWH(offset.dx + x0, offset.dy + y0, x1 - x0, y1 - y0),
            erase);
      }
    }

    band(0, _spec.railBand, (x) => _spec.railAlphaAt(x, w));
    band(_spec.railBand, size.height, (x) => _spec.pillAlphaAt(x, w));
    context.canvas.restore();
  }
}

extension on List<Widget> {
  Iterable<Widget> intersperse(Widget gap) sync* {
    for (var i = 0; i < length; i++) {
      if (i > 0) yield gap;
      yield this[i];
    }
  }
}

