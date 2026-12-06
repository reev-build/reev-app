import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/session_pane_registry.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

ValueListenable<SessionPaneState> _state() =>
    ValueNotifier<SessionPaneState>(const SessionPaneState(title: 't'));

void main() {
  test('a registered session is found, and unregistering empties it', () {
    final r = SessionPaneRegistry();
    final s = _state();
    r.register('s1', s);
    expect(r.of('s1'), same(s));
    expect(r.length, 1);
    r.unregister('s1', s);
    expect(r.of('s1'), isNull);
    expect(r.length, 0,
        reason: 'a closed screen must not leave a listenable behind');
  });

  test('two sessions keep two entries and do not collide', () {
    final r = SessionPaneRegistry();
    final a = _state();
    final b = _state();
    r.register('s1', a);
    r.register('s2', b);
    expect(r.length, 2);
    expect(r.of('s1'), same(a));
    expect(r.of('s2'), same(b));
  });

  test('a stale screen cannot evict the session that replaced it', () {
    final r = SessionPaneRegistry();
    final old = _state();
    final fresh = _state();
    r.register('s1', old);
    r.register('s1', fresh);
    r.unregister('s1', old);
    expect(r.of('s1'), same(fresh));
  });

  test('an unknown session is null, not a throw', () {
    expect(SessionPaneRegistry().of('nope'), isNull);
  });

  test('a listener is told when a session appears and when it goes', () async {
    // A surface that found nothing must be able to look again: absent now and
    // absent forever are different answers.
    final r = SessionPaneRegistry();
    var calls = 0;
    r.addListener(() => calls++);
    final s = _state();
    r.register('s1', s);
    await Future<void>.delayed(Duration.zero);
    expect(calls, 1, reason: 'the pane has to hear that the session arrived');
    r.unregister('s1', s);
    await Future<void>.delayed(Duration.zero);
    expect(calls, 2);
    // A stale screen unregistering after its successor must not notify: the
    // entry it wanted to remove is not there.
    r.register('s1', s);
    r.register('s1', _state());
    await Future<void>.delayed(Duration.zero);
    final before = calls;
    r.unregister('s1', s);
    await Future<void>.delayed(Duration.zero);
    expect(calls, before,
        reason: 'a stale screen must not wake the pane it no longer owns');
  });
}
