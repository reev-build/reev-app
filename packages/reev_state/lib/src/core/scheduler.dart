import 'dart:async';

/// Injectable clock + timers so retry/grace logic is testable with fake time.
abstract class Clock {
  int nowMs();
  Timer after(Duration d, void Function() cb);
  void scheduleFrame(void Function() cb);
}

class SystemClock implements Clock {
  const SystemClock();
  @override
  int nowMs() => DateTime.now().millisecondsSinceEpoch;
  @override
  Timer after(Duration d, void Function() cb) => Timer(d, cb);
  @override
  void scheduleFrame(void Function() cb) => scheduleMicrotask(cb);
}

/// Deterministic clock for tests.
class FakeClock implements Clock {
  int _now = 0;
  final List<_FakeTimer> _timers = [];
  final List<void Function()> _frames = [];
  @override
  int nowMs() => _now;
  @override
  Timer after(Duration d, void Function() cb) {
    final t = _FakeTimer(_now + d.inMilliseconds, cb);
    _timers.add(t);
    return t;
  }

  @override
  void scheduleFrame(void Function() cb) => _frames.add(cb);

  void flushFrames() {
    final f = List.of(_frames);
    _frames.clear();
    for (final c in f) {
      c();
    }
  }

  void advance(Duration d) {
    final target = _now + d.inMilliseconds;
    while (true) {
      final due = _timers.where((t) => t.active && t.at <= target).toList()
        ..sort((a, b) => a.at.compareTo(b.at));
      if (due.isEmpty) break;
      final t = due.first;
      _now = t.at;
      t.fire();
    }
    _now = target;
  }

  int get pendingTimers => _timers.where((t) => t.active).length;
}

class _FakeTimer implements Timer {
  _FakeTimer(this.at, this.cb);
  final int at;
  final void Function() cb;
  bool _active = true;
  bool get active => _active;
  void fire() {
    if (!_active) return;
    _active = false;
    cb();
  }

  @override
  void cancel() => _active = false;
  @override
  bool get isActive => _active;
  @override
  int get tick => 0;
}
