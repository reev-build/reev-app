import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';

/// The app's own launch and frame numbers.
///
/// The complaint this exists for is that the app feels heavy and slow to start,
/// and no screen recording answers it: a recording cannot be compared to the
/// next build, and an average hides exactly the stutter being complained about.
/// So the app measures itself and appends one JSON line per event to
/// `<support>/perf/perf.jsonl`:
///
///  * `launch` - one per process start: the marks below, in milliseconds from
///    the top of main(), plus whether this was the first launch (no rootfs
///    archive on disk yet, so the 90 MB asset copy is in the number) or a later
///    one. Those two are not comparable and are never summed.
///  * `resume` - one per return to the foreground: resume to the next painted
///    frame, which is the warm start the user actually feels.
///  * `mark` - a mark that arrived after the launch record was written, so a
///    late app_frame or a slow hub_ready is appended instead of dropped.
///  * `frames` - one per window of rendered frames (about 1-2 s), tagged with
///    the route that was on screen: frames over the 60 Hz budget, the worst
///    frame with its build/raster split, and p50/p95/p99. Windows, not averages,
///    because one 90 ms frame in a second of smooth scrolling is the problem.
///
/// The file outlives the process, so a later run reads the same shape and
/// compares against it. It is local: nothing is uploaded, and the harness reads
/// it over adb.
///
/// The writer is bounded and opt-in, because this is a diagnostic and not a
/// feature: debug builds write (a shipped build only when built with
/// `--dart-define=REEV_PERF=true`), and the file rotates at [maxBytes] with one
/// previous file kept, so the whole trace has a fixed ceiling on the device.
///
/// Marks are milliseconds from the top of main() unless a field says otherwise.
/// The part of a cold start before main() (process fork, engine init, the
/// activity's own creation) is invisible from Dart; `am start -W` covers that
/// in the harness, and the gap between the two is the answer to "how much of
/// this is ours".
/// Opt-in, and const: a debug build measures, and a shipped build measures only
/// when it was built with `--dart-define=REEV_PERF=true`. Every call site checks
/// this const, so `flutter build apk --release` with no flag compiles the writer
/// out of the snapshot instead of checking a flag at runtime. That is the whole
/// point of it being const: the writer cannot reach a user by accident, and the
/// proof is that its strings are not in libapp.so.
const bool kPerfEnabled = kDebugMode || bool.fromEnvironment('REEV_PERF');

class PerfTrace {
  PerfTrace._();
  static final PerfTrace instance = PerfTrace._();

  /// 60 Hz: a frame whose total span exceeds this arrived late.
  static const int budgetUs = 16667;

  static const int _schema = 1;
  static const String _dirName = 'perf';
  static const String _fileName = 'perf.jsonl';
  static const String _rotatedName = 'perf.1.jsonl';
  static const String _countName = 'launch.count';

  /// A fixed ceiling, not a growth curve: one file in use and one previous
  /// file, so the whole trace is bounded at twice this. A diagnostic that
  /// appends forever is how a device whose disk already filled once fills
  /// again, and this one is on by default in debug builds.
  static const int maxBytes = 256 * 1024;

  /// Set by CI (`--dart-define=REEV_BUILD_ID=<sha>`). 'local' otherwise, so a
  /// hand build is never mistaken for a measured one.
  static const String buildId =
      String.fromEnvironment('REEV_BUILD_ID', defaultValue: 'local');

  /// Demo builds have no hub: their `launch` record carries first_frame and
  /// app_frame but no hub_ready, and this flag says why.
  static const bool _demo = bool.fromEnvironment('REEV_DEMO');

  Stopwatch? _clock;
  final Map<String, int> _marks = <String, int>{};
  bool _started = false;
  bool _attached = false;
  bool _enabled = false;
  bool _launchWritten = false;
  String _launchId = '';
  int _launchIndex = 0;
  bool _firstLaunch = false;
  Timer? _safety;
  Timer? _flushTimer;
  Future<void> _writes = Future<void>.value();

  // Frame window: [total, build, raster] per frame, in microseconds.
  final List<List<int>> _frames = <List<int>>[];
  final Stopwatch _window = Stopwatch();
  String _screen = 'unknown';
  bool _firstFrameSeen = false;

  // Resume (warm start) timing.
  AppLifecycleState? _lastState;
  final Stopwatch _resumeClock = Stopwatch();
  bool _resumePending = false;

  /// True once the first frame has been reported, so a resume before it (the
  /// cold start's own transition to resumed) is not counted as a warm start.
  bool get hasFirstFrame => _firstFrameSeen;

  /// Starts the clock. Call at the very top of main(), before the binding:
  /// everything below is measured from here, including what main() itself does
  /// before runApp.
  void start(Stopwatch clock) {
    if (_started) return;
    _started = true;
    _clock = clock;
    _launchId = '${DateTime.now().millisecondsSinceEpoch}';
    _enabled = _shouldWrite();
    if (!_enabled) return;
    // Queued first, so the launch record cannot be appended before the counter
    // that says whether this was a first launch has been read.
    _writes = _writes.then((_) => _readCounter());
  }

  /// Installs frame and lifecycle observers. Needs the binding, so it runs
  /// after WidgetsFlutterBinding.ensureInitialized().
  void attach() {
    if (!_started || _attached) return;
    _attached = true;
    _window.start();
    try {
      SchedulerBinding.instance.addTimingsCallback(_onTimings);
      WidgetsBinding.instance.addObserver(_Observer(this));
      _lastState = WidgetsBinding.instance.lifecycleState;
    } catch (e) {
      debugPrint('REEV perf: frame tracking unavailable ($e)');
    }
    // A launch that never reaches app_frame (a failed boot) still has to leave
    // its marks behind, or the failure looks like a launch that never happened.
    _safety = Timer(const Duration(seconds: 60), () => _writeLaunch(final_: true));
    // A screen that paints a frame or two and then stops sends no further
    // timings callbacks, so the window's own close condition never runs again
    // and the stall reads as a screen that was never reached. This closes the
    // window on its own, every two seconds, for as long as the app is attached.
    _flushTimer = Timer.periodic(const Duration(seconds: 2), (_) {
      if (_frames.isNotEmpty) _flushWindow();
    });
  }

  /// Records a named step of the launch, once. A second call is ignored: the
  /// first value is the one that happened.
  void mark(String name) {
    if (_clock == null) return;
    final ms = _clock!.elapsedMilliseconds;
    _marks.putIfAbsent(name, () => ms);
    if (name == 'first_frame') {
      _firstFrameSeen = true;
      // The launch record is complete once the app's own UI has painted, which
      // is the last mark a launch has.
    }
    // app_frame and hub_failed complete a launch. Any mark that lands after the
    // record was written is appended instead of dropped: in a demo build the
    // hub is off by design, so hub_failed arrives before app_frame, and on a
    // slow hub app_frame arrives before hub_ready. Both directions happen.
    if (name == 'app_frame' || name == 'hub_failed') {
      _writeLaunch();
    } else if (_launchWritten) {
      _writeLateMarks();
    }
  }

  /// The route on screen. A change closes the current frame window first, so
  /// every window belongs to exactly one screen.
  void setScreen(String screen) {
    if (screen == _screen) return;
    _flushWindow();
    _screen = screen;
  }

  void _onTimings(List<FrameTiming> timings) {
    for (final t in timings) {
      _addFrame(t.totalSpan.inMicroseconds, t.buildDuration.inMicroseconds,
          t.rasterDuration.inMicroseconds);
    }
  }

  /// One frame into the open window. The engine callback and the test hook both
  /// come through here, so a test exercises the path the device takes.
  void _addFrame(int totalUs, int buildUs, int rasterUs) {
    _frames.add(<int>[totalUs, buildUs, rasterUs]);
    if (_frames.length >= 60 || _window.elapsedMilliseconds >= 2000) _flushWindow();
  }

  /// Test hook: one frame, as the engine would report it.
  @visibleForTesting
  void debugAddFrame(int totalUs, int buildUs, int rasterUs) =>
      _addFrame(totalUs, buildUs, rasterUs);

  /// Test hook: windows written so far. A screen that paints once and stalls
  /// must still produce one.
  @visibleForTesting
  int debugWindowFlushes = 0;

  void _flushWindow() {
    if (_frames.isEmpty) {
      _window
        ..reset()
        ..start();
      return;
    }
    debugWindowFlushes++;
    final windowMs = _window.elapsedMilliseconds;
    final byTotal = List<List<int>>.of(_frames)..sort((a, b) => a[0].compareTo(b[0]));
    var over = 0;
    var over2 = 0;
    for (final f in _frames) {
      if (f[0] > budgetUs) over++;
      if (f[0] > 2 * budgetUs) over2++;
    }
    final worst = byTotal.last;
    int pct(double p) => byTotal[((byTotal.length - 1) * p).round()][0];
    final rec = <String, Object?>{
      'kind': 'frames',
      'schema': _schema,
      'launch': _launchId,
      'build': buildId,
      'screen': _screen,
      'frames': _frames.length,
      'window_ms': windowMs,
      'budget_ms': budgetUs / 1000,
      'over_budget': over,
      'over_2x_budget': over2,
      'worst_total_ms': _ms(worst[0]),
      // The build/raster of the worst frame itself, not two independent worsts
      // from different frames: those two numbers are a bound, not a frame.
      'worst_build_ms': _ms(worst[1]),
      'worst_raster_ms': _ms(worst[2]),
      'p50_ms': _ms(pct(0.50)),
      'p95_ms': _ms(pct(0.95)),
      'p99_ms': _ms(pct(0.99)),
    };
    _frames.clear();
    _window
      ..reset()
      ..start();
    _append(rec);
  }

  /// Marks that arrived after the launch record was written, as their own
  /// record: the launch record keeps one shape, and nothing is lost.
  final Set<String> _marksWritten = <String>{};

  void _writeLateMarks() {
    final late = <String, int>{
      for (final e in _marks.entries)
        if (!_marksWritten.contains(e.key)) e.key: e.value,
    };
    if (late.isEmpty) return;
    _marksWritten.addAll(late.keys);
    _append(<String, Object?>{
      'kind': 'mark',
      'schema': _schema,
      'launch': _launchId,
      'build': buildId,
      'marks': late,
      'screen': _screen,
    });
  }

  void _writeLaunch({bool final_ = false}) {
    if (_launchWritten || _clock == null) return;
    if (!final_ && !_marks.containsKey('app_frame') && !_marks.containsKey('hub_failed')) {
      return;
    }
    _launchWritten = true;
    _marksWritten.addAll(_marks.keys);
    _safety?.cancel();
    _safety = null;
    _append(<String, Object?>{
      'kind': 'launch',
      'schema': _schema,
      'launch': _launchId,
      'build': buildId,
      'launch_index': _launchIndex,
      // First launch: the rootfs archive was not on disk, so the 90 MB copy and
      // the extraction are inside these numbers. Later launches are not.
      'first_launch': _firstLaunch,
      'demo': _demo,
      'marks': Map<String, int>.of(_marks),
      'device': Platform.operatingSystemVersion,
      'cpus': Platform.numberOfProcessors,
      'screen': _screen,
    });
  }

  void _onLifecycle(AppLifecycleState state) {
    final prev = _lastState;
    _lastState = state;
    if (state == AppLifecycleState.resumed) {
      if (!_firstFrameSeen || prev == AppLifecycleState.resumed) return;
      _resumeClock
        ..reset()
        ..start();
      _resumePending = true;
      // The resume may not schedule a frame by itself; ask for one so the
      // measurement is of the app's next paint, not of whenever it next repaints.
      try {
        WidgetsBinding.instance.ensureVisualUpdate();
      } catch (_) {}
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!_resumePending) return;
        _resumePending = false;
        _append(<String, Object?>{
          'kind': 'resume',
          'schema': _schema,
          'launch': _launchId,
          'build': buildId,
          'screen': _screen,
          'ms': _resumeClock.elapsedMilliseconds,
        });
      });
      return;
    }
    // Leaving the foreground: the window is closed here so the last second of
    // what the user was looking at is not lost with the process.
    if (state == AppLifecycleState.paused || state == AppLifecycleState.hidden) {
      _flushWindow();
    }
    if (state == AppLifecycleState.detached) {
      _flushTimer?.cancel();
      _flushTimer = null;
    }
  }

  Future<void> _append(Map<String, Object?> rec) {
    if (!_enabled) return Future<void>.value();
    _writes = _writes.then((_) async {
      try {
        final dir = Directory('${await _supportDir()}/$_dirName');
        if (!dir.existsSync()) dir.createSync(recursive: true);
        final f = File('${dir.path}/$_fileName');
        // Rotation, not growth: past the ceiling the live file becomes the one
        // previous file and a new one starts. Both are bounded, and the previous
        // file keeps the last launch that mattered.
        if (f.existsSync() && await f.length() > maxBytes) {
          final prev = File('${dir.path}/$_rotatedName');
          if (prev.existsSync()) prev.deleteSync();
          await f.rename(prev.path);
        }
        // Serialized through _writes and appended in one write: two windows
        // landing at once must not interleave inside a line.
        await f.writeAsString('${jsonEncode(rec)}\n', mode: FileMode.append, flush: true);
      } catch (e) {
        debugPrint('REEV perf: append failed ($e)');
      }
    });
    return _writes;
  }

  static double _ms(int us) => (us / 1000).roundToDouble();

  static bool _shouldWrite() {
    if (kIsWeb) return false;
    // `flutter test` sets FLUTTER_TEST: a widget test has no support directory
    // and no business writing files.
    if (Platform.environment['FLUTTER_TEST'] == 'true') return false;
    return kPerfEnabled;
  }

  static Future<String> _supportDir() async =>
      (await getApplicationSupportDirectory()).path;

  /// Reads and bumps the launch counter. The counter is the only way to tell a
  /// first launch (no archive on disk yet, so the 90 MB copy is inside the
  /// number) from a later one, and those two must never be averaged together.
  Future<void> _readCounter() async {
    try {
      final dir = Directory('${await _supportDir()}/$_dirName');
      if (!dir.existsSync()) dir.createSync(recursive: true);
      final count = File('${dir.path}/$_countName');
      final seen = count.existsSync() ? int.tryParse(count.readAsStringSync().trim()) ?? 0 : 0;
      _firstLaunch = seen == 0;
      _launchIndex = seen;
      count.writeAsStringSync('${seen + 1}');
    } catch (e) {
      debugPrint('REEV perf: no launch counter ($e)');
    }
  }
}

/// Forwards lifecycle changes to [PerfTrace] without making it a State.
class _Observer with WidgetsBindingObserver {
  _Observer(this._trace);
  final PerfTrace _trace;
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) => _trace._onLifecycle(state);
}
