import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/search_backend.dart';
import 'package:reev_app/sidebar/task_search_controller.dart';

/// Timer the test drives by hand, so debounce behaviour is deterministic
/// without depending on the wall clock.
class _FakeTimer implements Timer {
  _FakeTimer(this.duration, this.callback);

  final Duration duration;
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

class _Timers {
  final List<_FakeTimer> all = <_FakeTimer>[];

  Timer Function(Duration, void Function()) get factory =>
      (duration, callback) {
        final t = _FakeTimer(duration, callback);
        all.add(t);
        return t;
      };

  int get active => all.where((t) => t.isActive).length;

  /// Fires the newest still-active timer, the way a debounce would.
  void fireNewest() {
    for (final t in all.reversed) {
      if (t.isActive) {
        t.fire();
        return;
      }
    }
  }
}

/// Backend whose calls stay pending until the test completes them, so the
/// stale-result path can be exercised.
class _FakeBackend implements SearchBackend {
  _FakeBackend({
    this.statusValue =
        const SearchIndexStatus(sessions: 1, messages: 1, cliStoreConfigured: true),
    this.statusError,
  });

  final SearchIndexStatus statusValue;
  final Object? statusError;

  final Map<String, Completer<List<SessionHit>>> sessionCalls =
      <String, Completer<List<SessionHit>>>{};
  final Map<String, Completer<MessageSearchResult>> messageCalls =
      <String, Completer<MessageSearchResult>>{};

  /// Pages requested with an offset above zero, keyed by that offset.
  final Map<int, Completer<MessageSearchResult>> pageCalls =
      <int, Completer<MessageSearchResult>>{};

  /// Every offset asked for, in call order.
  final List<int> offsets = <int>[];

  /// Every request as query@offset, in call order, so a test can say which
  /// query asked for which page rather than only that some page was asked for.
  final List<String> requests = <String>[];
  int statusCalls = 0;
  int sessionCallCount = 0;

  @override
  Future<SearchIndexStatus> status() async {
    statusCalls++;
    final e = statusError;
    if (e != null) throw e;
    return statusValue;
  }

  @override
  Future<List<SessionHit>> sessions(String query) {
    sessionCallCount++;
    final c = Completer<List<SessionHit>>();
    sessionCalls[query] = c;
    return c.future;
  }

  @override
  Future<MessageSearchResult> messages(String query, {int offset = 0}) {
    offsets.add(offset);
    requests.add('$query@$offset');
    final c = Completer<MessageSearchResult>();
    if (offset == 0) {
      messageCalls[query] = c;
    } else {
      pageCalls[offset] = c;
    }
    return c.future;
  }

  void completeSessions(String query, List<SessionHit> hits) =>
      sessionCalls[query]!.complete(hits);

  void completeMessages(String query, List<MessageHit> hits, {bool degraded = false}) =>
      messageCalls[query]!.complete(MessageSearchResult(hits: hits, degraded: degraded));

  void failMessages(String query, Object error) =>
      messageCalls[query]!.completeError(error);

  @override
  Future<SessionFindResult> findInSession(String sessionId, String query,
          {int max = 500}) async =>
      SessionFindResult.empty;

  void completeMore(int offset, List<MessageHit> hits, {bool degraded = false}) =>
      pageCalls[offset]!.complete(MessageSearchResult(hits: hits, degraded: degraded));

  void failMore(int offset, Object error) =>
      pageCalls[offset]!.completeError(error);
}

SessionHit _session(String id) =>
    SessionHit(sessionId: id, title: id, projectId: '', updatedAt: 0, score: 1);

MessageHit _message(String id) => MessageHit(
      messageId: id,
      sessionId: id,
      sessionTitle: id,
      seq: 1,
      role: 'user',
      ts: 0,
      score: 1,
      snippet: 'hit $id',
      highlights: const [],
    );

void main() {
  test('debounces: three keystrokes make one call, with the last query', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('f');
    c.updateQuery('fi');
    c.updateQuery('fix');
    await pumpEventQueue();

    expect(timers.active, 1);
    expect(backend.sessionCalls, isEmpty);

    timers.fireNewest();
    await pumpEventQueue();

    expect(backend.sessionCalls.keys, ['fix']);
    expect(backend.messageCalls.keys, ['fix']);
    expect(backend.statusCalls, 1);
  });

  test('a late answer for an older query never reaches the view', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('a');
    timers.fireNewest();
    await pumpEventQueue();
    expect(backend.sessionCalls.keys, ['a']);

    c.updateQuery('ab');
    timers.fireNewest();
    await pumpEventQueue();
    expect(backend.sessionCalls.keys, ['a', 'ab']);

    // The old query lands after the text changed: dropped, not rendered.
    backend.completeSessions('a', [_session('old')]);
    backend.completeMessages('a', [_message('old')]);
    await pumpEventQueue();
    expect(c.sessions, isEmpty);
    expect(c.messages, isEmpty);
    expect(c.phase, SearchPhase.loading);

    backend.completeSessions('ab', [_session('new')]);
    backend.completeMessages('ab', [_message('new')]);
    await pumpEventQueue();
    expect(c.phase, SearchPhase.results);
    expect(c.sessions.single.sessionId, 'new');
    expect(c.messages.single.sessionId, 'new');
  });

  test('an empty query cancels the pending search and returns to idle', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    c.updateQuery('');
    await pumpEventQueue();

    expect(timers.active, 0);
    expect(c.phase, SearchPhase.idle);
    expect(c.query, isEmpty);
    expect(backend.sessionCalls, isEmpty);
  });

  test('no transport is unavailable, not an empty result', () async {
    final timers = _Timers();
    final c = TaskSearchController(backend: () => null, timerFactory: timers.factory);

    c.updateQuery('login');
    await pumpEventQueue();

    expect(c.phase, SearchPhase.unavailable);
    expect(c.unavailableReason, SearchUnavailableReason.noTransport);
    expect(timers.active, 0);
  });

  test('an empty index is reported as such and no query is sent', () async {
    final timers = _Timers();
    final backend = _FakeBackend(
      statusValue:
          const SearchIndexStatus(sessions: 0, messages: 0, cliStoreConfigured: false),
    );
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    expect(c.phase, SearchPhase.unavailable);
    expect(c.unavailableReason, SearchUnavailableReason.emptyIndex);
    expect(c.indexEmpty, isTrue);
    expect(backend.sessionCalls, isEmpty);
  });

  test('an index that is behind is carried out, and is not an empty index', () async {
    final timers = _Timers();
    final backend = _FakeBackend(
      statusValue: const SearchIndexStatus(
          sessions: 32, messages: 1, cliStoreConfigured: false, feedBehind: true),
    );
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    expect(c.indexBehind, isTrue);
    expect(c.indexEmpty, isFalse, reason: 'a behind index has rows; it is not empty');
    expect(c.phase, isNot(SearchPhase.unavailable), reason: 'the search still runs');
    expect(c.feedFailed, isFalse, reason: 'behind is not the same as failed');
  });

  test('a failed feed pass is its own flag, not just "behind"', () async {
    final timers = _Timers();
    final backend = _FakeBackend(
      statusValue: const SearchIndexStatus(
          sessions: 32,
          messages: 1,
          cliStoreConfigured: false,
          feedBehind: true,
          feedLastError: 'io: permission denied'),
    );
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    expect(c.indexBehind, isTrue);
    expect(c.feedFailed, isTrue);
  });

  test('one failed side keeps the other side and says results are partial', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    backend.completeSessions('login', [_session('s1')]);
    backend.failMessages('login', StateError('search.internal: boom'));
    await pumpEventQueue();

    expect(c.phase, SearchPhase.results);
    expect(c.partial, isTrue);
    expect(c.sessions.single.sessionId, 's1');
    expect(c.messages, isEmpty);
  });

  test('both sides failing is unavailable with the wire reason', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    backend.sessionCalls['login']!.completeError(StateError('search.internal: boom'));
    backend.messageCalls['login']!.completeError(StateError('search.internal: boom'));
    await pumpEventQueue();

    expect(c.phase, SearchPhase.unavailable);
    expect(c.unavailableReason, SearchUnavailableReason.failed);
  });

  test('a failed status check is unavailable with its reason, not empty', () async {
    final timers = _Timers();
    final backend = _FakeBackend(
      statusError: StateError(
          'TransportError(TransportErrorKind.other, fault.service.unknownCommand: host/search/status)'),
    );
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();

    expect(c.phase, SearchPhase.unavailable);
    expect(c.unavailableReason, SearchUnavailableReason.noChannel);
    expect(backend.sessionCalls, isEmpty);
  });

  test('retry skips the debounce and re-checks the index', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('login');
    timers.fireNewest();
    await pumpEventQueue();
    backend.completeSessions('login', [_session('s1')]);
    backend.completeMessages('login', [_message('m1')]);
    await pumpEventQueue();
    expect(c.phase, SearchPhase.results);

    c.retry();
    await pumpEventQueue();

    expect(backend.statusCalls, 2);
    expect(backend.sessionCallCount, 2);
    expect(timers.active, 0);
  });

  test('load more appends the next page and stops on a short one', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('hit');
    timers.fireNewest();
    await pumpEventQueue();
    backend.completeSessions('hit', <SessionHit>[]);
    backend.completeMessages(
      'hit',
      <MessageHit>[
        for (var i = 0; i < SearchBackend.pageSize; i++) _message('p$i'),
      ],
    );
    await pumpEventQueue();
    expect(c.phase, SearchPhase.results);
    expect(c.hasMore, isTrue);
    expect(c.messages.length, SearchBackend.pageSize);

    unawaited(c.loadMore());
    await pumpEventQueue();
    expect(backend.offsets, <int>[0, SearchBackend.pageSize]);
    expect(c.loadingMore, isTrue);

    backend.completeMore(SearchBackend.pageSize, <MessageHit>[_message('q0')]);
    await pumpEventQueue();
    expect(c.messages.length, SearchBackend.pageSize + 1);
    expect(c.messages.last.messageId, 'q0');
    expect(c.loadingMore, isFalse);
    // A short page is the end of the list: no "load more" is offered again.
    expect(c.hasMore, isFalse);

    unawaited(c.loadMore());
    await pumpEventQueue();
    expect(backend.offsets, <int>[0, SearchBackend.pageSize]);
  });

  test('a failed page keeps the rows on screen and offers a retry', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('hit');
    timers.fireNewest();
    await pumpEventQueue();
    backend.completeSessions('hit', <SessionHit>[]);
    backend.completeMessages(
      'hit',
      <MessageHit>[
        for (var i = 0; i < SearchBackend.pageSize; i++) _message('p$i'),
      ],
    );
    await pumpEventQueue();

    unawaited(c.loadMore());
    await pumpEventQueue();
    backend.failMore(SearchBackend.pageSize, StateError('down'));
    await pumpEventQueue();

    expect(c.phase, SearchPhase.results);
    expect(c.messages.length, SearchBackend.pageSize);
    expect(c.moreFailed, isTrue);
    expect(c.hasMore, isTrue);
    expect(c.loadingMore, isFalse);
  });

  test('a page that lands after the query changed is dropped', () async {
    final timers = _Timers();
    final backend = _FakeBackend();
    final c = TaskSearchController(backend: () => backend, timerFactory: timers.factory);

    c.updateQuery('hit');
    timers.fireNewest();
    await pumpEventQueue();
    backend.completeSessions('hit', <SessionHit>[]);
    backend.completeMessages(
      'hit',
      <MessageHit>[
        for (var i = 0; i < SearchBackend.pageSize; i++) _message('p$i'),
      ],
    );
    await pumpEventQueue();

    unawaited(c.loadMore());
    await pumpEventQueue();
    c.updateQuery('hit2');
    timers.fireNewest();
    await pumpEventQueue();

    backend.completeMore(SearchBackend.pageSize, <MessageHit>[_message('late')]);
    await pumpEventQueue();

    expect(c.messages.any((m) => m.messageId == 'late'), isFalse);
    expect(c.messages.length, SearchBackend.pageSize);
    // Three requests, and the third belongs to the new query, not to the old
    // one: hit asked for its first page, hit asked for page two, then hit2
    // asked for its own first page. Nothing asked for anything after the stale
    // page landed, which is what "dropped" means when the transport cannot
    // cancel a call.
    expect(backend.requests,
        <String>['hit@0', 'hit@${SearchBackend.pageSize}', 'hit2@0']);
    expect(backend.messageCalls.keys, contains('hit2'));
  });
}
