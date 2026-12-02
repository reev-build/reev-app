import 'dart:ui';

/// Parses the restricted SVG path data our paint-spec builders emit (and only
/// that): absolute M / L / H / V / Q / Z commands, numbers separated by
/// commas or spaces. Keeping the spec strings as the single source (same `d`
/// as the TS originals) and parsing here means the geometry exists exactly
/// once; the parser tolerates only what `timeline_tracks.dart`,
/// `timeline_arcs.dart`, `stream_chevrons.dart` and `arcArrowPath` produce.
Path parseSvgPath(String d) {
  final path = Path();
  final re = RegExp(r'([MLHVQZ])|(-?\d+(?:\.\d+)?)');
  double? lastX, lastY;
  String? pending;
  final nums = <double>[];

  void flush() {
    switch (pending) {
      case 'M':
        path.moveTo(nums[0], nums[1]);
        lastX = nums[0];
        lastY = nums[1];
      case 'L':
        path.lineTo(nums[0], nums[1]);
        lastX = nums[0];
        lastY = nums[1];
      case 'H':
        path.lineTo(nums[0], lastY!);
        lastX = nums[0];
      case 'V':
        path.lineTo(lastX!, nums[0]);
        lastY = nums[0];
      case 'Q':
        path.quadraticBezierTo(nums[0], nums[1], nums[2], nums[3]);
        lastX = nums[2];
        lastY = nums[3];
      case 'Z':
        path.close();
      case null:
        throw FormatException('path data starts without a command', d);
    }
    nums.clear();
  }

  const arity = {'M': 2, 'L': 2, 'H': 1, 'V': 1, 'Q': 4, 'Z': 0};
  for (final m in re.allMatches(d)) {
    final cmd = m.group(1);
    if (cmd != null) {
      pending = cmd;
      nums.clear();
      if (arity[cmd] == 0) flush();
      continue;
    }
    if (pending == null || pending == 'Z') {
      throw FormatException('number without a command', d);
    }
    nums.add(double.parse(m.group(2)!));
    if (nums.length == arity[pending]) flush();
  }
  if (nums.isNotEmpty) throw FormatException('truncated command', d);
  return path;
}
