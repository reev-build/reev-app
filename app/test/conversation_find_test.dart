import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/conversation_find.dart';
import 'package:reev_app/sidebar/search_backend.dart';

class _Timer implements Timer {
  _Timer(this.callback);
  final void Function() callback;
  bool _active = true;
  @override
  bool get isActive => _active;
  @override
  int get tick => 0;
  @override
  void cancel() => _active = false;
  void fire() {
    if (!_active) return;
    _active = false;
    callback();
  }
}

class _Backend implements SearchBackend {
  final Map<String, Completer<SessionFindResult>> calls =
      <String, Completer<SessionFindResult>>{};

  @override
  Future<SearchIndexStatus> status() async =>
      const SearchIndexStatus(sessions: 1, messages: 1, cliStoreConfigured: true);

  @override
  Future<MessageSearchResult> messages(String query, {int offset = 0}) async =>
      MessageSearchResult.empty;

  @override
  Future<List<SessionHit>> sessions(String query) async => <SessionHit>[];

  @override
  Future<SessionFindResult> findInSession(String sessionId, String query,
      {int max = 500}) {
    final c = Completer<SessionFindResult>();
    calls[query] = c;
    return c.future;
  }
}

FindMatch _match(int start, int end) =>
    FindMatch(messageId: 'm', seq: 0, start: start, end: end);

void main() {
  test('debounces to one request and answers with the matches', () async {
    final timers = <_Timer>[];
    final backend = _Backend();
    final c = ConversationFindController(
      backend: () => backend,
      sessionId: 's1',
      timerFactory: (d, cb) {
        final t = _Timer(cb);
        timers.add(t);
        return t;
      },
    );

    c.updateQuery('pay');
    c.updateQuery('paym');
    c.updateQuery('payme');
    await pumpEventQueue();
    expect(backend.calls, isEmpty);
    expect(c.searching, isTrue);

    timers.last.fire();
    await pumpEventQueue();
    expect(backend.calls.keys, ['payme']);

    backend.calls['payme']!.complete(SessionFindResult(
      matches: <FindMatch>[_match(4, 10), _match(40, 46)],
      truncated: false,
    ));
    await pumpEventQueue();

    expect(c.matches.length, 2);
    expect(c.activeIndex, 0);
    expect(c.activeMatch!.start, 4);
    expect(c.noResults, isFalse);
  });

  test('next and previous walk the matches and wrap', () async {
    final timers = <_Timer>[];
    final backend = _Backend();
    final c = ConversationFindController(
      backend: () => backend,
      sessionId: 's1',
      timerFactory: (d, cb) {
        final t = _Timer(cb);
        timers.add(t);
        return t;
      },
    );

    c.updateQuery('x');
    timers.last.fire();
    await pumpEventQueue();
    backend.calls['x']!.complete(SessionFindResult(
      matches: <FindMatch>[_match(1, 2), _match(3, 4), _match(5, 6)],
      truncated: false,
    ));
    await pumpEventQueue();

    expect(c.activeIndex, 0);
    c.next();
    expect(c.activeIndex, 1);
    c.next();
    c.next();
    expect(c.activeIndex, 0, reason: 'next wraps to the first match');
    c.previous();
    expect(c.activeIndex, 2, reason: 'previous wraps to the last match');
  });

  test('a truncated answer says so', () async {
    final timers = <_Timer>[];
    final backend = _Backend();
    final c = ConversationFindController(
      backend: () => backend,
      sessionId: 's1',
      timerFactory: (d, cb) {
        final t = _Timer(cb);
        timers.add(t);
        return t;
      },
    );

    c.updateQuery('x');
    timers.last.fire();
    await pumpEventQueue();
    backend.calls['x']!.complete(SessionFindResult(
      matches: <FindMatch>[_match(1, 2)],
      truncated: true,
    ));
    await pumpEventQueue();

    expect(c.truncated, isTrue);
    expect(c.matches.length, 1);
  });

  test('a failure is failed, not "no results"', () async {
    final timers = <_Timer>[];
    final backend = _Backend();
    final c = ConversationFindController(
      backend: () => backend,
      sessionId: 's1',
      timerFactory: (d, cb) {
        final t = _Timer(cb);
        timers.add(t);
        return t;
      },
    );

    c.updateQuery('x');
    timers.last.fire();
    await pumpEventQueue();
    backend.calls['x']!.completeError(StateError('down'));
    await pumpEventQueue();

    expect(c.failed, isTrue);
    expect(c.noResults, isFalse);
    expect(c.matches, isEmpty);
    expect(c.activeMatch, isNull);
  });

  test('pairing marks the row whose text carries the match', () {
    // 'payment' is 7 characters at offset 4 in 'the payment sheet hangs', and
    // the contract is [start, end) - so the range is (4, 11), not (4, 10).
    final marks = pairMatchesToRows(
      matches: <FindMatch>[_match(4, 11)],
      textByRowId: <String, String>{
        '7': 'the payment sheet hangs',
        '8': 'unrelated text here',
      },
      query: 'payment',
    );
    expect(marks.keys, <String>['7']);
    expect(marks['7'], <(int, int)>[(4, 11)]);
  });

  test('pairing refuses a range that does not cover the whole query', () {
    // A host range one character short of the query marks nothing: the row
    // would be tinted on a range that is not the match the user asked for.
    final short = pairMatchesToRows(
      matches: <FindMatch>[_match(4, 10)],
      textByRowId: <String, String>{'7': 'the payment sheet hangs'},
      query: 'payment',
    );
    expect(short, isEmpty);
    final long = pairMatchesToRows(
      matches: <FindMatch>[_match(4, 12)],
      textByRowId: <String, String>{'7': 'the payment sheet hangs'},
      query: 'payment',
    );
    expect(long, isEmpty);
  });

  test('pairing refuses a folded spelling and an ambiguous row', () {
    final folded = pairMatchesToRows(
      matches: <FindMatch>[_match(0, 5)],
      textByRowId: <String, String>{'3': 'مدرسة قريبة'},
      query: 'مدرسه',
    );
    expect(folded, isEmpty,
        reason: 'offsets do not point at the typed text, so there is no mark');

    final ambiguous = pairMatchesToRows(
      matches: <FindMatch>[_match(0, 4)],
      textByRowId: <String, String>{'1': 'same', '2': 'same'},
      query: 'same',
    );
    expect(ambiguous, isEmpty,
        reason: 'two rows carry the text; a mark on either could be wrong');
  });
}
