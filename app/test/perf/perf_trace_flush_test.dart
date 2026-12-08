// A screen that paints once and then stalls must still leave a frame window
// behind. Without the periodic flush it leaves nothing: the window's close
// condition lives inside the engine's timings callback, and a stalled screen
// sends no more of them, so the stall reads as a screen that was never reached.
//
// This is the shape the black session screen has: a few frames, then silence.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/perf/perf_trace.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('a stalled screen still writes a frame window', () async {
    final perf = PerfTrace.instance;
    perf.start(Stopwatch()..start());
    perf.attach();
    perf.setScreen('stalled');

    // One frame, then nothing at all.
    perf.debugAddFrame(400000, 150000, 230000);
    expect(perf.debugWindowFlushes, 0,
        reason: 'one frame is under both close conditions, so nothing has closed yet');

    // Longer than the flush interval and shorter than the 60 s launch timer.
    await Future<void>.delayed(const Duration(milliseconds: 2500));

    expect(perf.debugWindowFlushes, greaterThan(0),
        reason: 'the periodic flush must close the window without another frame');
  });
}
