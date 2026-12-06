import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

import 'fakes.dart';

ConversationRepository make(FakeTransport t, FakeClock c, List<ConversationState> sink) =>
    ConversationRepository(sessionId: 's1', transport: t, clock: c, onState: sink.add);

void main() {
  group('backgroundWorks', _backgroundWorksTests);
  group('subagents', _subagentsTests);
  group('applyDelta (canonical semantics)', () {
    test('append/upsert/delta/removed', () {
      var s = snap(1, [userRow(1), asstRow(2, 'he')]);
      s = applyDelta(s, {'op': 'row.delta', 'rowId': 2, 'path': 'text', 'append': 'llo'});
      expect(s.rows.window[1]['text'], 'hello');
      s = applyDelta(s, {'op': 'row.appended', 'row': asstRow(3, 'x')});
      expect(s.rows.totalCount, 3);
      s = applyDelta(s, {'op': 'row.upserted', 'row': asstRow(3, 'y')});
      expect(s.rows.window.last['text'], 'y');
      s = applyDelta(s, {'op': 'row.removed', 'fromRowId': 3});
      expect(s.rows.window.length, 2);
      expect(s.rows.totalCount, 2);
    });
    // A row id is unique in the projection, so the same id arriving twice is
    // one row. The pane builds one GlobalKey per row.id, and two rows sharing
    // a key is an assertion in debug and undefined reparenting in release.
    test('an append of an id already in the window is that row, not a second', () {
      final s = snap(1, [userRow(1), asstRow(2, 'he')]);
      final again = applyDelta(s, {'op': 'row.appended', 'row': asstRow(2, 'hello')});
      expect(again.rows.window.length, 2, reason: 'one id, one row');
      expect(again.rows.totalCount, 2, reason: 'a duplicate is not a new row');
      expect(again.rows.window[1]['text'], 'hello', reason: 'the later arrival wins');
      expect(identical(again.rows.window[0], s.rows.window[0]), isTrue,
          reason: 'the rows around it are untouched');
      expect(s.rows.window[1]['text'], 'he', reason: 'input is never mutated');
    });
    // thinking, then text, then thinking again: three rows, in wire order. The
    // second reasoning row must be its own row and not appended into the first
    // one - that conflation is what put reasoning and answer in one slot.
    test('a second reasoning row after the answer is its own row, in order', () {
      var t = snap(1, []);
      for (final r in const [
        {'rowId': 1, 'kind': 'reasoning', 'text': 'first', 'turnId': 't1'},
        {'rowId': 2, 'kind': 'assistantText', 'text': 'said', 'turnId': 't1'},
        {'rowId': 3, 'kind': 'reasoning', 'text': 'second', 'turnId': 't1'},
      ]) {
        t = applyDelta(t, {'op': 'row.appended', 'row': r});
      }
      expect([for (final r in t.rows.window) r['kind']],
          ['reasoning', 'assistantText', 'reasoning']);
      expect([for (final r in t.rows.window) r['text']],
          ['first', 'said', 'second']);
    });
    test('upsert/delta on unloaded row are no-ops (same reference)', () {
      final s = snap(1, [asstRow(5, 'a')]);
      expect(identical(applyDelta(s, {'op': 'row.upserted', 'row': asstRow(9, 'z')}), s), isTrue);
      expect(identical(applyDelta(s, {'op': 'row.delta', 'rowId': 9, 'path': 'text', 'append': 'q'}), s), isTrue);
    });
    test('row.delta only applies to streamable kinds/paths', () {
      final s = snap(1, [userRow(1), toolRow(2)]);
      final a = applyDelta(s, {'op': 'row.delta', 'rowId': 1, 'path': 'text', 'append': 'x'});
      expect(a.rows.window[0].containsKey('text'), isFalse);
      final b = applyDelta(s, {'op': 'row.delta', 'rowId': 2, 'path': 'output.text', 'append': 'out'});
      expect((b.rows.window[1]['output'] as Map)['text'], 'out');
      final c = applyDelta(b, {'op': 'row.delta', 'rowId': 2, 'path': 'inputText', 'append': '{"a"'});
      expect(c.rows.window[1]['inputText'], '{"a"');
    });
    test('removing the entire active branch clears anchors', () {
      final s = snap(1, [asstRow(4, 'a'), asstRow(5, 'b')]);
      final r = applyDelta(s, {'op': 'row.removed', 'fromRowId': 4});
      expect(r.rows.firstRowId, isNull);
      expect(r.rows.totalCount, 0);
    });
    test('state.updated replaces keys, never deep merges', () {
      var s = snap(1, []).copyWith(rest: {'goal': {'a': 1, 'b': 2}, 'phase': 'idle'});
      s = applyDelta(s, {'op': 'state.updated', 'patch': {'goal': {'a': 9}}});
      expect(s.rest['goal'], {'a': 9});
      expect(s.rest['phase'], 'idle');
    });
    test('input is never mutated', () {
      final s = snap(1, [asstRow(1, 'a')]);
      applyDelta(s, {'op': 'row.delta', 'rowId': 1, 'path': 'text', 'append': 'b'});
      expect(s.rows.window[0]['text'], 'a');
    });
  });

  group('window helpers', () {
    test('mergeOlderRows only takes rows before window, dedupes', () {
      final w = [asstRow(10, 'a'), asstRow(11, 'b')];
      final m = mergeOlderRows(w, [asstRow(8, 'x'), asstRow(9, 'y'), asstRow(10, 'dup')])!;
      expect(m.map(rowId), [8, 9, 10, 11]);
      expect(mergeOlderRows(w, [asstRow(12, 'z')]), isNull);
    });
    test('evictExcessOlderRows keeps newest 800', () {
      final big = [for (var i = 0; i < 900; i++) asstRow(i, 'r')];
      final e = evictExcessOlderRows(big);
      expect(e.length, 800);
      expect(rowId(e.first), 100);
      final small = [asstRow(1, 'a')];
      expect(identical(evictExcessOlderRows(small), small), isTrue);
    });
    test('incomplete leading turn detection and attempt cap', () {
      final s = snap(1, [asstRow(5, 'a')], first: 1); // older rows exist, no header
      expect(shouldAutoLoadIncompleteLeadingTurn(s, false), isTrue);
      expect(shouldAutoLoadIncompleteLeadingTurn(s, true), isFalse);
      var a = const AutoLoadAttempts('', 0);
      for (var i = 0; i < 3; i++) {
        a = nextAutoLoadAttempts(a, 'k')!;
      }
      expect(nextAutoLoadAttempts(a, 'k'), isNull);
      expect(nextAutoLoadAttempts(a, 'other'), isNotNull); // scope change resets
    });
  });

  group('ConversationRepository', () {
    late FakeTransport t;
    late FakeClock c;
    late List<ConversationState> sink;
    late ConversationRepository r;
    setUp(() {
      t = FakeTransport();
      c = FakeClock();
      sink = [];
      r = make(t, c, sink);
    });

    test('snapshot then contiguous delta applies; seq advances', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1)]), toSeq: 5), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.deltas([{'op': 'row.appended', 'row': asstRow(2, 'a')}], fromSeq: 5, toSeq: 6));
      c.flushFrames();
      expect(r.state.snapshot!.seq, 6);
      expect(r.state.snapshot!.rows.window.length, 2);
      expect(r.state.status, ConversationStatus.live);
    });

    test('late/duplicate frame is dropped silently', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1)]), toSeq: 5), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.deltas([{'op': 'row.appended', 'row': asstRow(2, 'a')}], fromSeq: 4, toSeq: 5));
      c.flushFrames();
      expect(r.state.snapshot!.rows.window.length, 1);
      expect(t.recoverCalls, isEmpty);
    });

    test('gap triggers same-sub recovery, base kept, nothing guessed', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1)]), toSeq: 5), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.deltas([{'op': 'row.appended', 'row': asstRow(9, 'late')}], fromSeq: 8, toSeq: 9));
      c.flushFrames();
      expect(t.recoverCalls, [5]);
      expect(r.state.snapshot!.seq, 5);
      expect(r.state.snapshot!.rows.window.length, 1);
    });

    test('recovery failure falls back to forced snapshot resubscribe', () async {
      t.recoverError = StateError('boom');
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1)]), toSeq: 5), subscribeMode: 'initial');
      r.requestRecovery();
      await pump();
      await pump();
      expect(t.forceSnapshotCalls.last, isTrue);
    });

    test('gap on a resume initial frame forces snapshot (no loop)', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1)]), toSeq: 5), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.deltas([], fromSeq: 7, toSeq: 8), subscribeMode: 'initial');
      await pump();
      expect(t.forceSnapshotCalls.last, isTrue);
    });

    test('snapshot replaces everything (never merges)', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(5, [userRow(1), asstRow(2, 'old')]), toSeq: 5), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.snapshot(snap(9, [userRow(7)]), toSeq: 9));
      expect(r.state.snapshot!.rows.window.map(rowId), [7]);
      expect(r.state.snapshot!.seq, 9);
    });

    test('streaming: 50 delta frames in one tick publish once', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(1, [asstRow(1, '')]), toSeq: 1), subscribeMode: 'initial');
      c.flushFrames();
      final before = r.publishCount;
      for (var i = 0; i < 50; i++) {
        r.handleFrame(ConversationFrame.deltas(
            [{'op': 'row.delta', 'rowId': 1, 'path': 'text', 'append': 'x'}],
            fromSeq: 1 + i, toSeq: 2 + i));
      }
      c.flushFrames(); // frame tick applies queue; publish is scheduled once
      c.flushFrames();
      expect(r.state.snapshot!.rows.window[0]['text'], 'x' * 50);
      expect(r.state.snapshot!.seq, 51);
      expect(r.publishCount - before, 1);
    });

    test('snapshot arriving while deltas are queued drops the stale queue', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(1, [asstRow(1, '')]), toSeq: 1), subscribeMode: 'initial');
      r.handleFrame(ConversationFrame.deltas(
          [{'op': 'row.delta', 'rowId': 1, 'path': 'text', 'append': 'stale'}], fromSeq: 1, toSeq: 2));
      r.handleFrame(ConversationFrame.snapshot(snap(10, [asstRow(1, 'fresh')]), toSeq: 10));
      c.flushFrames();
      expect(r.state.snapshot!.rows.window[0]['text'], 'fresh');
      expect(r.state.snapshot!.seq, 10);
    });

    group('backoff', () {
      test('runtime-recycle errors retry at 250/1000/3000/8000 then error', () async {
        t.subscribeResults.addAll(List.generate(5, (_) => const TransportError(TransportErrorKind.runtimeRecycled, 'x')));
        await r.connect();
        expect(r.state.status, ConversationStatus.connecting);
        for (final d in [250, 1000, 3000, 8000]) {
          expect(t.subscribeCalls, [250, 1000, 3000, 8000].indexOf(d) + 1);
          c.advance(Duration(milliseconds: d - 1));
          await pump();
          expect(t.subscribeCalls, [250, 1000, 3000, 8000].indexOf(d) + 1, reason: 'not yet at $d');
          c.advance(const Duration(milliseconds: 1));
          await pump();
        }
        expect(t.subscribeCalls, 5);
        expect(r.state.status, ConversationStatus.error);
        expect(c.pendingTimers, 0);
      });

      test('success resets the backoff', () async {
        t.subscribeResults.add(const TransportError(TransportErrorKind.runtimeRecycled, 'x'));
        await r.connect();
        c.advance(const Duration(milliseconds: 250));
        await pump();
        expect(r.state.status, ConversationStatus.live);
        t.subscribeResults.add(const TransportError(TransportErrorKind.runtimeRecycled, 'x'));
        await r.connect();
        c.advance(const Duration(milliseconds: 250)); // starts again at 250
        await pump();
        expect(r.state.status, ConversationStatus.live);
      });

      test('legacy brand strings classify as recycle (golden message forms)', () {
        for (final m in [
          'Reev agent transport closed',
          'ZCode agent transport closed',
          'fault.websocket.connectionClosed',
          'Reev Protocol client is disposed',
          'Reev Agent runtime is not running',
          'fault.subscription.runtimeRestarted'
        ]) {
          expect(TransportError.fromMessage(m).isRuntimeRecycle, isTrue, reason: m);
        }
        expect(TransportError.fromMessage('nope').isRuntimeRecycle, isFalse);
      });

      test('content fault never retries', () async {
        t.subscribeResults.add(TransportError.fromMessage('SUBSCRIPTION_CONTENT_REJECTED: bad'));
        await r.connect();
        c.advance(const Duration(minutes: 5));
        await pump();
        expect(t.subscribeCalls, 1);
        expect(r.state.status, ConversationStatus.error);
      });

      test('manual retry works after error and resets backoff', () async {
        t.subscribeResults.add(const TransportError(TransportErrorKind.other, 'x'));
        await r.connect();
        expect(r.state.status, ConversationStatus.error);
        await r.retry();
        expect(r.state.status, ConversationStatus.live);
      });
    });

    group('accepted-input grace', () {
      Future<void> setup() async {
        await r.connect();
        r.handleFrame(ConversationFrame.snapshot(snap(1, []), toSeq: 1), subscribeMode: 'initial');
        r.markCommandPending(const OptimisticCommand('cmd1', 'sendText', 0));
      }

      test('silent projection after 2s => recovery, command not replayed', () async {
        await setup();
        r.expectAcceptedInputProjection('cmd1');
        c.advance(const Duration(milliseconds: 1999));
        expect(t.recoverCalls, isEmpty);
        c.advance(const Duration(milliseconds: 1));
        expect(t.recoverCalls, [1]);
        expect(r.state.optimisticCommands.length, 1); // still pending, no fake row
      });

      test('row appears inside grace => settles, no recovery', () async {
        await setup();
        r.expectAcceptedInputProjection('cmd1');
        c.advance(const Duration(milliseconds: 500));
        r.handleFrame(ConversationFrame.deltas([{'op': 'row.appended', 'row': userRow(1, cmd: 'cmd1')}], fromSeq: 1, toSeq: 2));
        c.flushFrames();
        expect(r.state.optimisticCommands, isEmpty);
        c.advance(const Duration(seconds: 5));
        expect(t.recoverCalls, isEmpty);
      });

      test('engine row without sourceCommandId matches by turnId == ack inputId', () async {
        await setup();
        r.expectAcceptedInputProjection('cmd1', inputId: 'turn_x');
        c.advance(const Duration(milliseconds: 300));
        r.handleFrame(ConversationFrame.deltas([
          {'op': 'row.appended', 'row': {'rowId': 1, 'entityId': 'e1', 'kind': 'userInput', 'origin': 'realUser', 'turnId': 'turn_x', 'text': 'hi'}}
        ], fromSeq: 1, toSeq: 2));
        c.flushFrames();
        expect(r.state.optimisticCommands, isEmpty);
        c.advance(const Duration(seconds: 5));
        expect(t.recoverCalls, isEmpty);
      });

      test('queue item counts as accepted projection', () async {
        await setup();
        r.handleFrame(ConversationFrame.snapshot(snap(2, [], queue: [{'sourceCommandId': 'cmd1'}]), toSeq: 2));
        expect(r.state.optimisticCommands, isEmpty);
      });

      test('non-input commands settle via pendingCommands, not user row', () async {
        await r.connect();
        r.handleFrame(ConversationFrame.snapshot(snap(1, []), toSeq: 1), subscribeMode: 'initial');
        r.markCommandPending(const OptimisticCommand('c2', 'interrupt', 0));
        r.handleFrame(ConversationFrame.snapshot(snap(2, [], pending: [{'commandId': 'c2'}]), toSeq: 2));
        expect(r.state.optimisticCommands, isEmpty);
      });

      test('a non-realUser userInput row does NOT settle an input command', () async {
        await setup();
        r.handleFrame(ConversationFrame.snapshot(snap(2, [userRow(1, cmd: 'cmd1', origin: 'system')]), toSeq: 2));
        expect(r.state.optimisticCommands.length, 1);
      });
    });

    test('loadOlder prepends, no duplicate, honors cap', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(1, [asstRow(10, 'a')], first: 1), toSeq: 1), subscribeMode: 'initial');
      t.rangeRows = [for (var i = 1; i < 10; i++) asstRow(i, 'o')];
      await r.loadOlder();
      expect(r.state.snapshot!.rows.window.length, 10);
      expect(r.state.loadingOlder, isFalse);
      await r.loadOlder(); // firstRowId == window first now: nothing more
      expect(r.state.snapshot!.rows.window.length, 10);
    });

    test('close unsubscribes, cancels timers, ignores later frames', () async {
      await r.connect();
      r.handleFrame(ConversationFrame.snapshot(snap(1, []), toSeq: 1), subscribeMode: 'initial');
      r.markCommandPending(const OptimisticCommand('c', 'sendText', 0));
      r.expectAcceptedInputProjection('c');
      await r.close();
      expect(t.unsubscribed, contains('sub1'));
      expect(c.pendingTimers, 0);
      r.handleFrame(ConversationFrame.snapshot(snap(9, [userRow(1)]), toSeq: 9));
      expect(r.state.snapshot!.seq, 1);
      expect(r.state.status, ConversationStatus.closed);
    });

    test('superseded subscribe result is unsubscribed (no server leak)', () async {
      final slow = FakeTransport();
      final rr = make(slow, c, sink);
      final f1 = rr.connect();
      final f2 = rr.connect(forceSnapshot: true);
      await Future.wait([f1, f2]);
      expect(slow.unsubscribed, contains('sub1'));
      expect(rr.state.subscriptionId, 'sub2');
    });
  });
  markStoppedLocallyTests();
  clearLastErrorTests();
}

void markStoppedLocallyTests() {
  group('markStoppedLocally (stop timeout fallback)', () {
    test('clears the running control locally; the next snapshot wins', () async {
      final t = FakeTransport();
      final c = FakeClock();
      final sink = <ConversationState>[];
      final r = make(t, c, sink);
      await r.connect();
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(1, []).copyWith(rest: {
                'control': {'phase': 'running', 'canStop': true}
              }),
              toSeq: 1),
          subscribeMode: 'initial');
      expect((r.state.snapshot!.rest['control'] as Map)['phase'], 'running');
      r.markStoppedLocally();
      final ctrl = r.state.snapshot!.rest['control'] as Map;
      expect(ctrl['phase'], 'interrupted');
      expect(ctrl['canStop'], false);
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(2, []).copyWith(rest: {
                'control': {'phase': 'running', 'canStop': true}
              }),
              toSeq: 2),
          subscribeMode: 'initial');
      expect((r.state.snapshot!.rest['control'] as Map)['phase'], 'running');
      await r.close();
    });

    test('no-op when idle or snapshotless', () async {
      final t = FakeTransport();
      final c = FakeClock();
      final sink = <ConversationState>[];
      final r = make(t, c, sink);
      await r.connect();
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(1, []).copyWith(rest: {
                'control': {'phase': 'idle'}
              }),
              toSeq: 1),
          subscribeMode: 'initial');
      r.markStoppedLocally();
      expect((r.state.snapshot!.rest['control'] as Map)['phase'], 'idle');
      // No snapshot at all: still a no-op.
      final t2 = FakeTransport();
      final sink2 = <ConversationState>[];
      final r2 = make(t2, c, sink2);
      r2.markStoppedLocally();
      expect(r2.state.snapshot, isNull);
      await r.close();
    });
  });
}

void clearLastErrorTests() {
  group('clearLastError (dismissing a turn error banner)', () {
    test('clears lastError in the local snapshot; the next snapshot wins',
        () async {
      final t = FakeTransport();
      final c = FakeClock();
      final sink = <ConversationState>[];
      final r = make(t, c, sink);
      await r.connect();
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(1, []).copyWith(rest: {
                'control': {
                  'phase': 'error',
                  'canStop': false,
                  'lastError': {'kind': 'bad_request', 'message': 'x'},
                }
              }),
              toSeq: 1),
          subscribeMode: 'initial');
      expect((r.state.snapshot!.rest['control'] as Map)['lastError'], isNotNull);
      r.clearLastError();
      final ctrl = r.state.snapshot!.rest['control'] as Map;
      expect(ctrl['lastError'], isNull);
      // The phase is left alone: the composer reads canStop, not the phase.
      expect(ctrl['phase'], 'error');
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(2, []).copyWith(rest: {
                'control': {'phase': 'running', 'canStop': true, 'lastError': null}
              }),
              toSeq: 2),
          subscribeMode: 'initial');
      expect((r.state.snapshot!.rest['control'] as Map)['lastError'], isNull);
      await r.close();
    });

    test('no-op without a control block or a lastError', () async {
      final t = FakeTransport();
      final c = FakeClock();
      final sink = <ConversationState>[];
      final r = make(t, c, sink);
      await r.connect();
      r.handleFrame(
          ConversationFrame.snapshot(
              snap(1, []).copyWith(rest: {
                'control': {'phase': 'running', 'canStop': true}
              }),
              toSeq: 1),
          subscribeMode: 'initial');
      final before = r.state.snapshot;
      r.clearLastError();
      expect(identical(r.state.snapshot, before), isTrue);
      await r.close();
    });
  });
}

void _backgroundWorksTests() {
  test('snapshot exposes backgroundWorks from the wire rest map', () {
    final s = ConversationSnapshot(seq: 1, rest: {
      'backgroundWorks': [
        {'workId': 'w1', 'kind': 'bash', 'title': 'npm run dev', 'status': 'running'},
        {'workId': 'w2', 'kind': 'agent', 'title': 'review', 'status': 'done'},
      ]
    });
    expect(s.backgroundWorks, hasLength(2));
    expect(s.backgroundWorks.first['workId'], 'w1');
    final empty = ConversationSnapshot(seq: 1);
    expect(empty.backgroundWorks, isEmpty);
  });
}

void _subagentsTests() {
  test('running subagents carry the engine childSessionId', () {
    final s = ConversationSnapshot(seq: 1, rest: {
      'subagents': {
        'revision': 4,
        'childSessionIds': ['child-1', 'child-2'],
        'running': [
          {'childSessionId': 'child-1', 'subagentType': 'explore', 'title': 'Map the settings lane'},
        ],
        'endedTotal': 3,
      },
    });
    expect(s.runningSubagents, hasLength(1));
    expect(s.runningSubagents.first['childSessionId'], 'child-1');
    expect(s.subagentChildSessionIds, {'child-1', 'child-2'});
  });

  test('no projection: empty, never throws', () {
    final s = ConversationSnapshot(seq: 1, rest: const {});
    expect(s.runningSubagents, isEmpty);
    expect(s.subagentChildSessionIds, isEmpty);
    expect(s.subagents, isNull);
  });
}
