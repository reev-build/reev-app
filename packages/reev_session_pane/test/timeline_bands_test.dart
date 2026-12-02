import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/timeline_bands.dart';

void main() {
  test('no alongside: no bands, linear edges are rails', () {
    expect(foldPhaseBands(3, const [[], [], []]), isEmpty);
    final f = foldPhaseEdges(3, const [], [(from: 0, to: 1), (from: 1, to: 2)]);
    expect(f.rails.map((r) => '${r.from}>${r.to}'), ['0>1', '1>2']);
    expect(f.arcs, isEmpty);
  });

  test('two parallel phases fold into a 2-track band with fork and merge', () {
    // phases 0 -> (1 || 2) -> 3; alongside is symmetrized
    final bands = foldPhaseBands(4, const [[], [], [1], []]);
    expect(bands.length, 1);
    expect(bands.single.from, 1);
    expect(bands.single.to, 2);
    expect(bands.single.tracks, [[1], [2]]);
    final f = foldPhaseEdges(4, bands, [
      (from: 0, to: 1), (from: 0, to: 2), (from: 1, to: 3), (from: 2, to: 3),
    ]);
    expect(f.bands.single.pred, 0);
    expect(f.bands.single.join, 3);
    final kinds = f.rails.map((r) => '${r.from}>${r.to}:${r.kind?.name ?? ""}').toList();
    expect(kinds, containsAll(['0>1:', '0>2:fork', '1>3:', '2>3:merge', '1>2:twin']));
    expect(f.arcs, isEmpty);
  });

  test('a stream joins the two stations onto one track and dissolves the band', () {
    expect(foldPhaseBands(2, const [[], [0]], const [StreamSpec(0, 1)]), isEmpty);
  });

  test('back edge becomes a top arc; arc lanes colour by overlap', () {
    final f = foldPhaseEdges(3, const [], [(from: 0, to: 1), (from: 1, to: 2), (from: 2, to: 0)]);
    expect(f.arcs.single.from, 2);
    final lanes = assignArcLanes([(from: 0, to: 3), (from: 1, to: 2), (from: 4, to: 5)]);
    expect(lanes.map((a) => a.lane), [0, 1, 0]);
    expect(arcLaneCount(lanes), 2);
  });
}
