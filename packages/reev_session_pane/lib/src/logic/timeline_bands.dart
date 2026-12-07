// Port of workflow-timeline/timeline-bands.ts. Index-only: no ids, ink, pixels.
import 'dart:math' as math;

class StreamSpec {
  const StreamSpec(this.from, this.to);
  final int from;
  final int to;
}

class PhaseBand {
  PhaseBand(this.from, this.to, this.tracks);
  final int from;
  final int to;
  final List<List<int>> tracks;
}

class BoundBand extends PhaseBand {
  BoundBand(super.from, super.to, super.tracks, {this.pred, this.join});
  final int? pred;
  final int? join;
}

enum TimelineRailKind { fork, merge, twin, stream }

class RailSpec {
  const RailSpec(this.from, this.to, [this.kind]);
  final int from;
  final int to;
  final TimelineRailKind? kind;
}

class ArcSpec {
  const ArcSpec(
      {required this.from,
      required this.to,
      required this.air,
      this.stream = false});
  final int from;
  final int to;
  final int air;
  final bool stream;
}

class PhaseEdgeFold {
  const PhaseEdgeFold(this.bands, this.rails, this.arcs);
  final List<BoundBand> bands;
  final List<RailSpec> rails;
  final List<ArcSpec> arcs;
}

class _Span {
  _Span(this.from, this.to);
  final int from;
  int to;
}

bool _inRange(int i, int count) => i >= 0 && i < count;

List<PhaseBand> foldPhaseBands(
  int count,
  List<List<int>> alongside, [
  List<StreamSpec> streams = const [],
]) {
  final n = math.max(0, count);
  final near = List.generate(n, (_) => <int>{});
  for (var i = 0; i < n; i++) {
    for (final j in (i < alongside.length ? alongside[i] : const <int>[])) {
      if (j < 0 || j >= n || j == i) continue;
      near[i].add(j);
      near[j].add(i);
    }
  }
  final seen = List.filled(n, false);
  final spans = <_Span>[];
  for (var root = 0; root < n; root++) {
    if (seen[root] || near[root].isEmpty) continue;
    var from = root, to = root;
    final stack = [root];
    seen[root] = true;
    while (stack.isNotEmpty) {
      final i = stack.removeLast();
      if (i < from) from = i;
      if (i > to) to = i;
      for (final j in near[i]) {
        if (seen[j]) continue;
        seen[j] = true;
        stack.add(j);
      }
    }
    spans.add(_Span(from, to));
  }
  spans.sort((a, b) => a.from.compareTo(b.from));
  final merged = <_Span>[];
  for (final span in spans) {
    if (merged.isNotEmpty && span.from <= merged.last.to) {
      merged.last.to = math.max(merged.last.to, span.to);
    } else {
      merged.add(_Span(span.from, span.to));
    }
  }
  final reach = _streamReach(n, streams);
  bool apart(int i, int j) =>
      near[i].contains(j) && !reach[i].contains(j) && !reach[j].contains(i);
  final out = <PhaseBand>[];
  for (final span in merged) {
    final tracks = <List<int>>[];
    for (var i = span.from; i <= span.to; i++) {
      List<int>? free;
      for (final members in tracks) {
        if (!members.any((m) => apart(i, m))) {
          free = members;
          break;
        }
      }
      if (free == null) {
        tracks.add([i]);
      } else {
        free.add(i);
      }
    }
    if (tracks.length > 1) out.add(PhaseBand(span.from, span.to, tracks));
  }
  return out;
}

List<Set<int>> _streamReach(int count, List<StreamSpec> streams) {
  final next = List.generate(count, (_) => <int>[]);
  for (final s in streams) {
    if (!_inRange(s.from, count) || !_inRange(s.to, count)) continue;
    if (s.from != s.to) next[s.from].add(s.to);
  }
  return [
    for (var start = 0; start < count; start++)
      () {
        final reached = <int>{};
        final stack = [...next[start]];
        while (stack.isNotEmpty) {
          final i = stack.removeLast();
          if (reached.contains(i)) continue;
          reached.add(i);
          stack.addAll(next[i]);
        }
        return reached;
      }(),
  ];
}

T? bandOf<T extends PhaseBand>(List<T> bands, int i) {
  for (final b in bands) {
    if (b.from <= i && i <= b.to) return b;
  }
  return null;
}

int trackOf(List<PhaseBand> bands, int i) {
  final band = bandOf(bands, i);
  if (band == null) return 0;
  final t = band.tracks.indexWhere((m) => m.contains(i));
  return t < 0 ? 0 : t;
}

List<BoundBand> _bindBands(
    int count, List<PhaseBand> bands, List<({int from, int to})> edges) {
  bool outside(int i) => i >= 0 && i < count && bandOf(bands, i) == null;
  return [
    for (final band in bands)
      () {
        final before = band.from - 1;
        final after = band.to + 1;
        final pred = outside(before) &&
            edges.any((e) =>
                e.from == before && identical(bandOf(bands, e.to), band));
        final join = outside(after) &&
            edges.any(
                (e) => e.to == after && identical(bandOf(bands, e.from), band));
        return BoundBand(band.from, band.to, band.tracks,
            pred: pred ? before : null, join: join ? after : null);
      }(),
  ];
}

List<RailSpec> _bandRails(List<BoundBand> bands, Set<String> streamed) {
  final rails = <RailSpec>[];
  for (final band in bands) {
    for (var track = 0; track < band.tracks.length; track++) {
      final members = band.tracks[track];
      for (var k = 1; k < members.length; k++) {
        final from = members[k - 1], to = members[k];
        rails.add(RailSpec(from, to,
            streamed.contains('$from>$to') ? TimelineRailKind.stream : null));
      }
      if (band.pred != null) {
        rails.add(RailSpec(band.pred!, members.first,
            track == 0 ? null : TimelineRailKind.fork));
      }
      if (band.join != null) {
        rails.add(RailSpec(members.last, band.join!,
            track == 0 ? null : TimelineRailKind.merge));
      }
    }
    for (var i = band.from; i < band.to; i++) {
      if (trackOf(bands, i) != trackOf(bands, i + 1)) {
        rails.add(RailSpec(i, i + 1, TimelineRailKind.twin));
      }
    }
  }
  return rails;
}

PhaseEdgeFold foldPhaseEdges(
  int count,
  List<PhaseBand> folded,
  List<({int from, int to})> edges, [
  List<StreamSpec> streams = const [],
]) {
  final bands = _bindBands(count, folded, edges);
  final top =
      math.max(1, bands.fold<int>(1, (m, b) => math.max(m, b.tracks.length))) -
          1;
  final streamed = <String>{
    for (final s in streams)
      if (_inRange(s.from, count) && _inRange(s.to, count)) '${s.from}>${s.to}',
  };
  final rails = _bandRails(bands, streamed);
  final arcs = <ArcSpec>[];
  for (final key in streamed) {
    final parts = key.split('>').map(int.parse).toList();
    final from = parts[0], to = parts[1];
    if (from == to) continue;
    final source = bandOf(bands, from);
    final target = bandOf(bands, to);
    if (source == null && target == null) {
      if (to == from + 1) {
        rails.add(RailSpec(from, to, TimelineRailKind.stream));
      } else {
        arcs.add(ArcSpec(air: top, from: from, to: to, stream: true));
      }
      continue;
    }
    if (source == null || !identical(source, target)) continue;
    final track = trackOf(bands, from);
    if (track != trackOf(bands, to)) continue;
    final members = source.tracks[track];
    final at = members.indexOf(from) + 1;
    if (at >= members.length || members[at] != to) {
      arcs.add(ArcSpec(air: track, from: from, to: to, stream: true));
    }
  }
  for (final edge in edges) {
    final source = bandOf(bands, edge.from);
    final target = bandOf(bands, edge.to);
    if (source == null && target == null) {
      if (edge.to == edge.from + 1) {
        rails.add(RailSpec(edge.from, edge.to));
      } else {
        arcs.add(ArcSpec(air: top, from: edge.from, to: edge.to));
      }
      continue;
    }
    if (source != null && identical(source, target)) {
      final track = trackOf(bands, edge.from);
      if (track != trackOf(bands, edge.to)) {
        if (edge.to < edge.from) {
          arcs.add(ArcSpec(air: top, from: source.to, to: source.from));
        }
        continue;
      }
      final members = source.tracks[track];
      final at = members.indexOf(edge.from) + 1;
      if (at >= members.length || members[at] != edge.to) {
        arcs.add(ArcSpec(air: track, from: edge.from, to: edge.to));
      }
      continue;
    }
    if (source != null && target == null && edge.to == source.to + 1) continue;
    if (source == null && target != null && edge.from == target.from - 1)
      continue;
    final from = source == null ? edge.from : source.to;
    final to = target == null ? edge.to : target.from;
    if (source != null && target != null && source.to + 1 == target.from) {
      rails.add(RailSpec(from, to));
      continue;
    }
    arcs.add(ArcSpec(air: top, from: from, to: to));
  }
  final streamRails = <String>{
    for (final r in rails)
      if (r.kind == TimelineRailKind.stream) '${r.from}>${r.to}',
  };
  return PhaseEdgeFold(
    bands,
    _order([
      for (final r in rails)
        if (r.kind != null || !streamRails.contains('${r.from}>${r.to}')) r,
    ]),
    _dedupe(arcs, (a) => '${a.air}:${a.from}>${a.to}:${a.stream ? "s" : ""}',
        (a) => a.from, (a) => a.to),
  );
}

List<T> _dedupe<T>(List<T> items, String Function(T) key, int Function(T) from,
    int Function(T) to) {
  final seen = <String>{};
  final out = <T>[];
  for (final item in items) {
    if (from(item) == to(item) || seen.contains(key(item))) continue;
    seen.add(key(item));
    out.add(item);
  }
  return out;
}

List<RailSpec> _order(List<RailSpec> rails) {
  final deduped = _dedupe(
      rails,
      (r) => '${r.from}>${r.to}:${r.kind?.name ?? ""}',
      (r) => r.from,
      (r) => r.to);
  // Stable sort (JS Array.sort is stable; Dart's is not guaranteed).
  final indexed = [for (var i = 0; i < deduped.length; i++) (i, deduped[i])];
  indexed.sort((a, b) {
    final c = a.$2.from != b.$2.from
        ? a.$2.from.compareTo(b.$2.from)
        : a.$2.to.compareTo(b.$2.to);
    return c != 0 ? c : a.$1.compareTo(b.$1);
  });
  return [for (final e in indexed) e.$2];
}

class PlacedArc {
  const PlacedArc(this.from, this.to, this.lane);
  final int from;
  final int to;
  final int lane;
}

int arcLaneCount(List<PlacedArc> arcs) =>
    arcs.fold<int>(0, (m, a) => math.max(m, a.lane + 1));

List<PlacedArc> assignArcLanes(List<({int from, int to})> pairs) {
  final placed = <({int lo, int hi, int lane})>[];
  return [
    for (final pair in pairs)
      () {
        final lo = math.min(pair.from, pair.to);
        final hi = math.max(pair.from, pair.to);
        final taken = <int>{
          for (final o in placed)
            if (math.max(lo, o.lo) <= math.min(hi, o.hi)) o.lane,
        };
        var lane = 0;
        while (taken.contains(lane)) {
          lane++;
        }
        placed.add((lo: lo, hi: hi, lane: lane));
        return PlacedArc(pair.from, pair.to, lane);
      }(),
  ];
}

List<int> assignAirLanes(List<ArcSpec> arcs) {
  final lanes = List.filled(arcs.length, 0);
  final airs = <int>{for (final a in arcs) a.air};
  for (final air in airs) {
    final at = <int>[
      for (var i = 0; i < arcs.length; i++)
        if (arcs[i].air == air) i,
    ];
    final placed = assignArcLanes([
      for (final i in at) (from: arcs[i].from, to: arcs[i].to),
    ]);
    for (var k = 0; k < at.length; k++) {
      lanes[at[k]] = placed[k].lane;
    }
  }
  return lanes;
}
