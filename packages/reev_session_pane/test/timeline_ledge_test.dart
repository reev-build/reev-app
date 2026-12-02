import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/timeline_ledge.dart';

void main() {
  test('ledgeWidth', () {
    expect(ledgeWidth(0), 0);
    expect(ledgeWidth(1), 8 + 10 + 8);
    expect(ledgeWidth(2), 8 + 26 + 8);
    expect(ledgeWidth(3), 8 + 42 + 8);
    expect(ledgeWidth(4), 8 + 42 + 26 + 8);
  });

  test('unmeasured viewport or empty timeline folds nothing', () {
    expect(foldStations(5, 0, 0).isEmpty, true);
    expect(foldStations(0, 0, 400).isEmpty, true);
  });

  test('no fold when everything fits', () {
    expect(foldStations(2, 0, 400).isEmpty, true);
  });

  test('scrolled right folds left stations to the left ledge', () {
    // lamps at 17, 209, 401, 593; viewport 400 scrolled 300 -> -283, -91, 101, 293.
    final f = foldStations(4, 300, 400);
    expect(f.left, [0, 1]);
    expect(f.right, isEmpty);
  });

  test('fixed point: wider ledge swallows the next station', () {
    // scrollLeft 200: x = -183, 9, 201, 393, 585. pass1 left lw=0 -> [0]; right none, 585>400 -> [4].
    // pass2: lw = 26+40=66 -> [0,1] (9<66); rw=26+40 -> x>334: 393 -> 3? plus 585.
    final f = foldStations(5, 200, 400);
    expect(f.left, [0, 1]);
    expect(f.right.contains(4), true);
  });

  test('keep is never folded', () {
    final f = foldStations(4, 300, 400, keep: 0);
    expect(f.left.contains(0), false);
  });

  test('inset shifts lamps', () {
    final a = foldStations(3, 0, 300);
    final b = foldStations(3, 0, 300, inset: 12);
    expect(a.right.length <= b.right.length, true);
  });

  test('ledgeLamps shows content-end three and a count', () {
    var r = ledgeLamps([1, 2], LedgeSide.left);
    expect(r.shown, [1, 2]);
    expect(r.more, 0);
    r = ledgeLamps([0, 1, 2, 3, 4], LedgeSide.left);
    expect(r.shown, [2, 3, 4]);
    expect(r.more, 2);
    r = ledgeLamps([0, 1, 2, 3, 4], LedgeSide.right);
    expect(r.shown, [0, 1, 2]);
    expect(r.more, 2);
  });

  test('ledgeStubWidth', () {
    const fold = TimelineFold(left: [0], right: [3]);
    expect(ledgeStubWidth(const TimelineFold(), LedgeSide.left, 0, 400), 0);
    // left: lampX(1)=209 - scroll 250 - 6 - inner(18) = -65 -> 0
    expect(ledgeStubWidth(fold, LedgeSide.left, 250, 400), 0);
    // left: 209 - 100 - 6 - 18 = 85
    expect(ledgeStubWidth(fold, LedgeSide.left, 100, 400), 85);
    // right: open=2: 400 - 18 - (384+168-100) = -70 -> 0 ; scroll 300: 400-18-(552-300)=130
    expect(ledgeStubWidth(fold, LedgeSide.right, 100, 400), 0);
    expect(ledgeStubWidth(fold, LedgeSide.right, 300, 400), 130);
  });

  test('mask spec: none without overflow; bands per side', () {
    expect(timelineMaskSpec(noFold, 30, const EdgeOverflow(left: false, right: false)), isNull);
    final m = timelineMaskSpec(
        const TimelineFold(left: [0, 1]), 30, const EdgeOverflow(left: true, right: true))!;
    expect(m.railLeftClear, ledgeWidth(2) + 8);
    expect(m.railRightClear, 0);
    expect(m.railLeftFade && m.railRightFade && m.pillLeftFade && m.pillRightFade, true);
    expect(m.railAlphaAt(0, 400), 0);
    expect(m.railAlphaAt(m.railLeftClear, 400), 0);
    expect(m.railAlphaAt(m.railLeftClear + 40, 400), 1);
    expect(m.pillAlphaAt(0, 400), 0);
    expect(m.pillAlphaAt(20, 400), 0.5);
    expect(m.pillAlphaAt(380, 400), 0.5);
    expect(m.pillAlphaAt(200, 400), 1);
    final onlyRight = timelineMaskSpec(noFold, 30, const EdgeOverflow(left: false, right: true))!;
    expect(onlyRight.pillAlphaAt(0, 400), 1);
    expect(onlyRight.railAlphaAt(400, 400), 0);
  });

  test('scrollbarThumb', () {
    expect(scrollbarThumb(0, 400, 400), isNull);
    expect(scrollbarThumb(0, 0, 400), isNull);
    final t = scrollbarThumb(0, 400, 800)!;
    expect(t.width, 200);
    expect(t.left, 0);
    expect(scrollbarThumb(400, 400, 800)!.left, 200);
    expect(scrollbarThumb(9999, 400, 800)!.left, 200);
    expect(scrollbarThumb(0, 100, 100000)!.width, 24);
  });

  test('camera flight ends on landing or user takeover', () {
    expect(flightAfterScroll(null, 5), isNull);
    const f = CameraFlight(index: 2, target: 500, from: 0);
    expect(flightAfterScroll(f, 499.5), isNull);
    expect(flightAfterScroll(f, 200)!.from, 200);
    expect(identical(flightAfterScroll(f, 0), f), true);
    final mid = f.withFrom(200);
    expect(flightAfterScroll(mid, 100), isNull);
    expect(flightAfterScroll(mid, 300)!.from, 300);
  });

  test('stationCameraLeft centres and clamps', () {
    expect(stationCameraLeft(0, 400), 0);
    expect(stationCameraLeft(3, 400), 576 - 116);
    expect(stationCameraLeft(3, 400, 12), 588 - 116);
    expect(railKey(1, 2), '1>2');
  });
}
