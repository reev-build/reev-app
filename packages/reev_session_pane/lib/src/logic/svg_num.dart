/// Number formatting for SVG path data, matching JS template interpolation:
/// integers print without a fraction (136, not 136.0), fractions print their
/// shortest round-trip form (1.3), negative zero prints 0. The paint-spec
/// builders emit the same `d` strings as the TS originals, so the tests can
/// pin them verbatim and the widget side parses them back into a Path.
String svgNum(num v) {
  if (v is int) return v.toString();
  final d = v.toDouble();
  if (d == d.roundToDouble() && d.abs() < 1e15) return d.toInt().toString();
  return d.toString();
}
