import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/status_dots.dart';
import '../../logic/timeline_geometry.dart';
import '../../logic/timeline_ledge.dart';
import '../../logic/timeline_model.dart';
import '../../logic/workflow_graph.dart';
import 'station_rows.dart';
import 'status_lamp.dart';

/// The ledge and the scrollbar (WorkflowTimelineLedge.tsx).
///
/// The ledge: stations folded off one side of the viewport draw as a row of
/// the same 10px lamp (one per 16px), joined by short rail segments in that
/// edge's ink, with a short stub segment toward the first open station and a
/// `+n` at the far end when more than three folded stations share the side.
/// Each lamp is a button: tapping it flies the camera back to that station.
/// Folded stations are not drawn in the content; the ledge lamp IS the
/// station.
///
/// The scrollbar: a 2px line at the bottom of the timeline, track in border
/// colour, thumb in foreground-subtlest; hidden (opacity 0) at rest, shown
/// while the pointer is over the card or the view is scrolling; the track
/// thickens to 4px on hover. The thumb drags, tapping the track pages.

/// One short ledge rail segment (Segment in the original): a 1px line in
/// foreground-subtlest, invisible (but space-holding) when there is no rail
/// between the pair. A twin pair (two stations of a band folded onto the
/// ledge) is not one line but two 1px lines 2px apart: the ledge flattens
/// the band, and the pair of parallel lines is the only remaining mark of
/// "at the same time".
class LedgeSegment extends StatelessWidget {
  const LedgeSegment({super.key, required this.rail, required this.width});

  final TimelineRail? rail;
  final double width;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    if (rail?.kind == TimelineRailKind.twin) {
      return SizedBox(
        width: width,
        height: 8,
        child: Stack(
          children: [
            Positioned(
              top: 3,
              left: 0,
              right: 0,
              child: Container(height: 1, color: c.foregroundSubtlest),
            ),
            Positioned(
              top: 5,
              left: 0,
              right: 0,
              child: Container(height: 1, color: c.foregroundSubtlest),
            ),
          ],
        ),
      );
    }
    return Opacity(
      opacity: rail == null ? 0 : 1,
      child: SizedBox(
        width: width,
        height: 8,
        child: Center(
          child: Container(height: 1, color: c.foregroundSubtlest),
        ),
      ),
    );
  }
}

/// Port of WorkflowLedge.
class WorkflowLedge extends StatelessWidget {
  const WorkflowLedge({
    super.key,
    required this.side,
    required this.indexes,
    required this.stations,
    required this.rails,
    required this.stubWidth,
    required this.top,
    required this.nameOf,
    required this.onSelect,
  });

  final LedgeSide side;

  /// Stations folded onto this side (ascending).
  final List<int> indexes;
  final List<TimelineStation> stations;

  /// Rails between adjacent stations, keyed by station PAIR (a banded
  /// station grows several segments).
  final Map<String, TimelineRail> rails;

  /// Width of the short rail between ledge and first open station;
  /// 0 = not drawn.
  final double stubWidth;

  /// Top of the rail row (the ledge sits at lamp height).
  final double top;
  final String Function(int index) nameOf;
  final void Function(int index) onSelect;

  @override
  Widget build(BuildContext context) {
    if (indexes.isEmpty) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final type = context.typography;
    final c = context.colors;
    final shownMore = ledgeLamps(indexes, side);
    final shown = shownMore.shown;
    final more = shownMore.more;
    final stubRail = side == LedgeSide.left
        ? rails[railKey(indexes.last, indexes.last + 1)]
        : rails[railKey(indexes.first - 1, indexes.first)];
    final stub =
        stubWidth > 0 ? LedgeSegment(rail: stubRail, width: stubWidth) : null;
    final count = more > 0
        ? SizedBox(
            width: 26,
            child: Text(
              '+$more',
              textAlign: TextAlign.center,
              style: type.monoBase.copyWith(
                fontSize: 10,
                color: c.foregroundSubtlest,
              ),
            ),
          )
        : null;
    final lamps = <Widget>[
      for (var k = 0; k < shown.length; k++) ...[
        if (k > 0)
          LedgeSegment(
            rail: rails[railKey(shown[k - 1], shown[k])],
            width: ledgePitch - ledgeLamp,
          ),
        _LedgeLamp(
          station: stations[shown[k]],
          label: '${nameOf(shown[k])} · ${_statusLabel(s, stations[shown[k]])}',
          onTap: () => onSelect(shown[k]),
        ),
      ],
    ];
    return Positioned(
      left: side == LedgeSide.left ? 0 : null,
      right: side == LedgeSide.right ? 0 : null,
      top: top,
      height: railRow,
      child: Semantics(
        container: true,
        label: s.tf(
          side == LedgeSide.left
              ? 'chatToolCallWorkflowTimelineLedgeEarlier'
              : 'chatToolCallWorkflowTimelineLedgeLater',
          {'count': '${indexes.length}'},
        ),
        child: Padding(
          padding: EdgeInsets.only(
            left: side == LedgeSide.left ? ledgePad : 0,
            right: side == LedgeSide.right ? ledgePad : 0,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (side == LedgeSide.left) ...[
                if (count != null) count,
                ...lamps,
                if (stub != null) stub,
              ],
              if (side == LedgeSide.right) ...[
                if (stub != null) stub,
                ...lamps,
                if (count != null) count,
              ],
            ],
          ),
        ),
      ),
    );
  }

  static String _statusLabel(PaneStrings s, TimelineStation station) {
    final key = switch (station.status ?? StepRunStatus.pending) {
      StepRunStatus.done => 'chatToolCallWorkflowGraphStatusDone',
      StepRunStatus.running => 'chatToolCallWorkflowGraphStatusRunning',
      StepRunStatus.failed => 'chatToolCallWorkflowGraphStatusFailed',
      StepRunStatus.pending => 'chatToolCallWorkflowGraphStatusPending',
    };
    return s.t(key);
  }
}

class _LedgeLamp extends StatelessWidget {
  const _LedgeLamp({
    required this.station,
    required this.label,
    required this.onTap,
  });

  final TimelineStation station;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: label,
      child: InkWell(
        borderRadius: BorderRadius.circular(ledgeLamp / 2 + 4),
        onTap: onTap,
        child: SizedBox(
          // 10px lamp with the original's 4px halo of hit room around it.
          width: ledgeLamp + 8,
          height: railRow,
          child: Center(
            child: LandAnimation(
              active: true,
              child: StatusLamp(
                spec: stationLamp(station.status, station.hole),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Port of WorkflowTimelineScrollbar. The widget is only the bar; the host
/// (z9 composition) owns the ScrollController and feeds viewport values.
class WorkflowTimelineScrollbar extends StatefulWidget {
  const WorkflowTimelineScrollbar({
    super.key,
    required this.scrollLeft,
    required this.clientWidth,
    required this.scrollWidth,
    required this.scrolling,
    required this.visible,
    required this.onScrollTo,
  });

  final double scrollLeft;
  final double clientWidth;
  final double scrollWidth;

  /// Viewport's 800ms scrolling flag: the bar stays visible while it holds.
  final bool scrolling;

  /// Pointer over the card (the original's group-hover).
  final bool visible;

  /// Set the scroll position (logical pixels from the start).
  final ValueChanged<double> onScrollTo;

  @override
  State<WorkflowTimelineScrollbar> createState() =>
      _WorkflowTimelineScrollbarState();
}

class _WorkflowTimelineScrollbarState extends State<WorkflowTimelineScrollbar> {
  bool _dragging = false;
  bool _hover = false;
  double _dragStartX = 0;
  double _dragStartLeft = 0;

  @override
  Widget build(BuildContext context) {
    final thumb = scrollbarThumb(
        widget.scrollLeft, widget.clientWidth, widget.scrollWidth);
    if (thumb == null) return const SizedBox.shrink();
    final s = PaneStrings.of(context);
    final c = context.colors;
    final range = widget.scrollWidth - widget.clientWidth;
    final ratio = widget.scrollWidth / widget.clientWidth;
    final thick = _hover || _dragging;
    final shown = widget.visible || widget.scrolling || _dragging;
    final valueNow =
        (100 * widget.scrollLeft.clamp(0.0, range) / range).round();

    return MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() => _hover = false),
      child: AnimatedOpacity(
        opacity: shown ? 1 : 0,
        duration: const Duration(milliseconds: 150),
        child: Semantics(
          label: s.t('chatToolCallWorkflowTimelineScrollbar'),
          value: '$valueNow',
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            // Tap on the track pages toward the tap; the composition turns
            // this into a smooth scroll (unless reduced motion).
            onTapDown: (d) {
              final direction = d.localPosition.dx < thumb.left ? -1 : 1;
              widget.onScrollTo(
                  (widget.scrollLeft + direction * widget.clientWidth)
                      .clamp(0.0, range));
            },
            child: SizedBox(
              height: 12,
              child: Stack(
                alignment: Alignment.bottomCenter,
                children: [
                  AnimatedContainer(
                    duration: const Duration(milliseconds: 150),
                    height: thick ? 4 : 2,
                    decoration: BoxDecoration(
                      color: c.border,
                      borderRadius: BorderRadius.circular(2),
                    ),
                  ),
                  Positioned(
                    left: thumb.left,
                    bottom: 0,
                    width: thumb.width,
                    child: Listener(
                      // The DOM original measures the drag from pointerdown;
                      // Flutter's drag-start details only arrive after the
                      // touch slop, so the down position comes from a Listener.
                      onPointerDown: (e) => _dragStartX = e.position.dx,
                      child: GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onHorizontalDragStart: (d) {
                          _dragging = true;
                          _dragStartLeft = widget.scrollLeft;
                          setState(() {});
                        },
                        onHorizontalDragUpdate: (d) {
                          widget.onScrollTo((_dragStartLeft +
                                  (d.globalPosition.dx - _dragStartX) * ratio)
                              .clamp(0.0, range));
                        },
                        onHorizontalDragEnd: (_) =>
                            setState(() => _dragging = false),
                        onHorizontalDragCancel: () =>
                            setState(() => _dragging = false),
                        child: AnimatedContainer(
                          duration: const Duration(milliseconds: 150),
                          height: thick ? 4 : 2,
                          decoration: BoxDecoration(
                            color: c.foregroundSubtlest,
                            borderRadius: BorderRadius.circular(2),
                          ),
                        ),
                      ),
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
