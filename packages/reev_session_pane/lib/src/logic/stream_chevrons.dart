// Port of the pure part of WorkflowStreamChevrons.tsx: the chevron group for
// stream rails. The track breaks in the MIDDLE of its visible span by
// [streamGap]; the gap holds `›››` glyphs, 5px apart, each 2.6 x 6.4 with a
// 1.35 round stroke, pointing along the flow. The ink lives on the chevrons:
// faint (nothing has passed) is workflow-trace, strong (passed, not passing
// now) workflow-trace-strong, march (both ends running) the warning colour,
// the three lighting up along the flow (1.2s cycle, 0.15s apart). The track
// itself never moves; only the chevrons do. The spine uses them vertically:
// two glyphs pointing down.
import 'svg_num.dart';

const double streamGap = 22;
const double _pitch = 5;
const double _halfWidth = 1.3;
const double _halfHeight = 3.2;

/// Animation stagger between chevrons along the flow (seconds).
const double streamStaggerS = 0.15;

/// One flow cycle of the chevron group (seconds).
const double streamCycleS = 1.2;

enum StreamDirection { right, left, down }

/// The paths of one chevron group: centred on (x, y), [count] glyphs spread
/// along [direction] and pointing that way.
List<String> streamChevronPaths(
  double x,
  double y,
  StreamDirection direction, [
  int count = 3,
]) {
  final sign = direction == StreamDirection.left ? -1 : 1;
  return [
    for (var k = 0; k < count; k++)
      _chevron(x, y, direction, (k - (count - 1) / 2) * _pitch * sign, sign),
  ];
}

String _chevron(
    double x, double y, StreamDirection direction, double offset, int sign) {
  if (direction == StreamDirection.down) {
    final cy = y + offset;
    return 'M${svgNum(x - _halfHeight)},${svgNum(cy - _halfWidth)} '
        'L${svgNum(x)},${svgNum(cy + _halfWidth)} '
        'L${svgNum(x + _halfHeight)},${svgNum(cy - _halfWidth)}';
  }
  final cx = x + offset;
  return 'M${svgNum(cx - _halfWidth * sign)},${svgNum(y - _halfHeight)} '
      'L${svgNum(cx + _halfWidth * sign)},${svgNum(y)} '
      'L${svgNum(cx - _halfWidth * sign)},${svgNum(y + _halfHeight)}';
}

/// Bounds of a chevron group box (the DOM StreamChevronsBox): the SVG is
/// centred on the host point, the host breaks its own line there.
({double width, double height}) streamChevronBox(StreamDirection direction,
    [int count = 3]) {
  final vertical = direction == StreamDirection.down;
  final long = (count - 1) * _pitch + 2 * _halfHeight + 2;
  return vertical
      ? (width: 2 * _halfHeight + 2, height: long)
      : (width: long, height: 2 * _halfHeight + 2);
}
