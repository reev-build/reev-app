import 'dart:async';

import 'package:reev_state/reev_state.dart';
import 'package:riverpod/riverpod.dart';
import 'package:test/test.dart';

import 'fakes.dart';

const ws = WorkspaceKey('/w');

Map<String, dynamic> sess(String id, int at, {String title = 't'}) =>
    {'sessionId': id, 'workspaceId': '/w', 'title': title, 'lastActivityAt': at};

class FakeIndexTransport implements SessionsIndexTransport {
  final results = <Object>[];
  int calls = 0;
  final unsub = <String>[];
  void Function(SessionsIndexFrame)? onFrame;
  @override
  Future<String> subscribe(String w, {required void Function(SessionsIndexFrame) onFrame}) async {
    calls++;
    this.onFrame = onFrame;
    if (results.isNotEmpty) {
      final r = results.removeAt(0);
      if (r is! String) throw r;
      return r;
    }
    return 'i$calls';
  }

  @override
  Future<void> unsubscribe(String id) async => unsub.add(id);
}

class FakeRepo implements ResourceRepository<Json> {
  List<Json> items = [];
  Completer<List<Json>>? gate;
  int listCalls = 0;
  final ops = <String>[];
  @override
  Future<List<Json>> list(WorkspaceKey k, String scope) {
    listCalls++;
    return gate != null ? gate!.future : Future.value(List.of(items));
  }

  @override
  Future<void> setEnabled(WorkspaceKey k, String s, String id, bool e) async => ops.add('enable:$id:$e');
  @override
  Future<Json> create(WorkspaceKey k, String s, Map<String, dynamic> i) async {
    ops.add('create:${i['source']}');
    items.add({'id': 'n${items.length}', ...i});
    return items.last;
  }

  @override
  Future<Json> update(WorkspaceKey k, String s, String id, Map<String, dynamic> p) async => throw UnimplementedError();
  @override
  Future<void> delete(WorkspaceKey k, String s, String id) async {
    ops.add('del:$id');
    items.removeWhere((x) => x['id'] == id);
  }
}

void main() {
  group('sessions index', () {
    test('pure apply: snapshot replaces; contiguous deltas upsert/remove', () {
      var st = const SessionsIndexState();
      var r = applySessionsIndexFrame(st, SessionsIndexFrame.snapshot({
        'workspaceId': '/w', 'logEpoch': 'e1', 'sessions': [sess('a', 1), sess('b', 2)]
      }, toSeq: 10));
      st = r.state;
      expect(st.sessions.length, 2);
      expect(st.ordered.first['sessionId'], 'b');
      r = applySessionsIndexFrame(st, SessionsIndexFrame.deltas([
        {'op': 'session.upserted', 'session': sess('a', 9)},
        {'op': 'session.removed', 'sessionId': 'b'},
      ], fromSeq: 10, toSeq: 11));
      expect(r.gap, isFalse);
      expect(r.state.seq, 11);
      expect(r.state.sessions.keys, ['a']);
      expect(r.state.sessions['a']!['lastActivityAt'], 9);
    });
    test('gap and stale frames', () {
      final st = const SessionsIndexState().copyWith(seq: 10);
      expect(applySessionsIndexFrame(st, SessionsIndexFrame.deltas([], fromSeq: 12, toSeq: 13)).gap, isTrue);
      final dup = applySessionsIndexFrame(st, SessionsIndexFrame.deltas([], fromSeq: 8, toSeq: 10));
      expect(dup.gap, isFalse);
      expect(identical(dup.state, st), isTrue);
    });
    test('notifier: transient retry 250/1000/3000, then error, then slow recovery heals', () async {
      final t = FakeIndexTransport();
      final clock = FakeClock();
      t.results.addAll([StateError('x'), StateError('x'), StateError('x'), StateError('x')]);
      final c = ProviderContainer(overrides: [
        sessionsIndexTransportProvider.overrideWithValue(t),
        clockProvider.overrideWithValue(clock),
      ]);
      c.listen(sessionsIndexProvider(ws), (_, __) {});
      await pump();
      expect(t.calls, 1);
      for (final d in [250, 1000, 3000]) {
        clock.advance(Duration(milliseconds: d));
        await pump();
      }
      expect(t.calls, 4);
      expect(c.read(sessionsIndexProvider(ws)).status, SessionsIndexStatus.error);
      clock.advance(const Duration(seconds: 5)); // first error-recovery delay
      await pump();
      expect(t.calls, 5);
      expect(c.read(sessionsIndexProvider(ws)).status, SessionsIndexStatus.live);
    });
    test('gap frame triggers resubscribe; dispose unsubscribes', () async {
      final t = FakeIndexTransport();
      final c = ProviderContainer(overrides: [
        sessionsIndexTransportProvider.overrideWithValue(t),
        clockProvider.overrideWithValue(FakeClock()),
      ]);
      final sub = c.listen(sessionsIndexProvider(ws), (_, __) {});
      await pump();
      t.onFrame!(SessionsIndexFrame.snapshot({'workspaceId': '/w', 'logEpoch': 'e', 'sessions': []}, toSeq: 5));
      t.onFrame!(SessionsIndexFrame.deltas([], fromSeq: 9, toSeq: 10));
      await pump();
      expect(t.calls, 2);
      sub.close();
      c.dispose();
      await pump();
      expect(t.unsub, contains('i2'));
    });
  });

  group('conversationProvider (Riverpod wiring)', () {
    test('autoDispose closes the subscription; frames reach state', () async {
      final t = FakeTransport();
      final clock = FakeClock();
      final c = ProviderContainer(overrides: [
        conversationTransportProvider.overrideWithValue(t),
        clockProvider.overrideWithValue(clock),
      ]);
      final sub = c.listen(conversationProvider('s1'), (_, __) {});
      await pump();
      await pump();
      expect(t.subscribeCalls, 1);
      t.onFrame!('sub1', ConversationFrame.snapshot(snap(3, [userRow(1)]), toSeq: 3));
      clock.flushFrames();
      expect(c.read(conversationProvider('s1')).snapshot!.seq, 3);
      c.read(conversationProvider('s1').notifier).markCommandPending('c1', 'sendText');
      clock.flushFrames();
      expect(c.read(conversationProvider('s1')).optimisticCommands.length, 1);
      sub.close();
      await pump();
      await pump();
      expect(t.unsubscribed, contains('sub1'));
    });
    test('two sessions are independent instances', () async {
      final t = FakeTransport();
      final c = ProviderContainer(overrides: [
        conversationTransportProvider.overrideWithValue(t),
        clockProvider.overrideWithValue(FakeClock()),
      ]);
      c.listen(conversationProvider('a'), (_, __) {});
      c.listen(conversationProvider('b'), (_, __) {});
      await pump();
      await pump();
      expect(t.subscribeCalls, 2);
    });
  });

  group('composer drafts', () {
    ProviderContainer mk(MemoryKvStore kv, FakeClock clock) => ProviderContainer(overrides: [
          kvStoreProvider.overrideWithValue(kv),
          clockProvider.overrideWithValue(clock),
        ]);
    const scope = ComposerScope('ns', 'host', 'proj');
    test('debounced write; survives restart; scoped', () {
      final kv = MemoryKvStore();
      final clock = FakeClock();
      final c = mk(kv, clock);
      final n = c.read(composerDraftProvider(scope).notifier);
      n.setText('hel');
      n.setText('hello');
      expect(kv.keys().where((k) => k.startsWith('zcode-v4-composer-drafts:v1:')), isEmpty);
      clock.advance(const Duration(milliseconds: composerDraftDebounceMs));
      expect(kv.keys().length, 1);
      final c2 = mk(kv, FakeClock());
      expect(c2.read(composerDraftProvider(scope)).text, 'hello');
      expect(c2.read(composerDraftProvider(const ComposerScope('ns', 'host', 'other'))).text, '');
    });
    test('dispose flushes pending write; flush() is immediate; clear removes', () {
      final kv = MemoryKvStore();
      final clock = FakeClock();
      final c = mk(kv, clock);
      c.listen(composerDraftProvider(scope), (_, __) {});
      c.read(composerDraftProvider(scope).notifier).setText('typed');
      c.dispose();
      expect(mk(kv, FakeClock()).read(composerDraftProvider(scope)).text, 'typed');
      final c3 = mk(kv, FakeClock());
      c3.read(composerDraftProvider(scope).notifier).clear();
      expect(mk(kv, FakeClock()).read(composerDraftProvider(scope)).text, '');
    });
    test('clear keeps the model pick in memory but not in prefs', () {
      final kv = MemoryKvStore();
      final c = mk(kv, FakeClock());
      c.listen(composerDraftProvider(scope), (_, __) {});
      final n = c.read(composerDraftProvider(scope).notifier);
      n.setText('typed');
      n.update((d) => d.copyWith(modelSelection: {'providerId': 'a', 'modelId': 'm', 'thought': 0}));
      n.clear();
      final d = c.read(composerDraftProvider(scope));
      expect(d.text, '');
      expect(d.mention, isNull);
      expect(d.modelSelection, {'providerId': 'a', 'modelId': 'm', 'thought': 0});
      c.dispose();
      expect(mk(kv, FakeClock()).read(composerDraftProvider(scope)).modelSelection, isNull);
    });
    test('corrupt stored drafts yield empty draft', () {
      final kv = MemoryKvStore()..setItem('zcode-v4-composer-drafts:v1:ns:host', '{{');
      expect(mk(kv, FakeClock()).read(composerDraftProvider(scope)).text, '');
    });
    test('pending task draft: ensure/bind/mark/release/complete + uuid validation', () {
      final kv = MemoryKvStore();
      var i = 0;
      final d = PendingTaskDrafts(PrefsRepository(kv), newId: () => '00000000-0000-4000-8000-00000000000${i++}');
      final a = d.ensure(scope);
      expect(d.ensure(scope).draftId, a.draftId);
      d.bind(scope, a.draftId, '/w');
      d.markCommand(scope, a.draftId, 'c1', 's1');
      expect(() => d.markCommand(scope, a.draftId, 'c2', null), throwsStateError);
      d.markCommand(scope, a.draftId, 'c1', 's1'); // same command is idempotent
      d.releaseCommand(scope, a.draftId, 'c1');
      expect(d.read(scope)!.commandId, isNull);
      expect(d.read(scope)!.workspacePath, '/w');
      d.complete(scope, a.draftId);
      expect(d.read(scope), isNull);
      kv.setItem('zcode-pending-task-draft:v1:${scope.key}', '{"draftId":"not-a-uuid"}');
      expect(d.read(scope), isNull);
    });
    test('attachment uploads lifecycle', () {
      final c = ProviderContainer();
      c.listen(attachmentUploadsProvider(scope), (_, __) {});
      final n = c.read(attachmentUploadsProvider(scope).notifier);
      n.add(const AttachmentUpload('a', 'x.png'));
      n.progress('a', 7);
      expect(c.read(attachmentUploadsProvider(scope)).single.progress, 1.0);
      n.fail('a', 'network');
      expect(n.allReady, isFalse);
      n.retry('a');
      expect(c.read(attachmentUploadsProvider(scope)).single.retries, 1);
      n.done('a', 'ref1');
      expect(n.allReady, isTrue);
      n.clear();
      expect(c.read(attachmentUploadsProvider(scope)), isEmpty);
    });
  });

  group('workspace resources', () {
    ProviderContainer mk(FakeRepo r) =>
        ProviderContainer(overrides: [hooksRepositoryProvider.overrideWithValue(r), mcpRepositoryProvider.overrideWithValue(r)]);
    test('loads, toggles, deletes through one generic pattern', () async {
      final r = FakeRepo()..items = [{'id': 'h1'}, {'id': 'h2'}];
      final c = mk(r);
      final p = hooksProvider(const ResourceArg(ws));
      c.listen(p, (_, __) {});
      await pump();
      await pump();
      expect(c.read(p).items.length, 2);
      await c.read(p.notifier).setEnabled('h1', false);
      await c.read(p.notifier).remove('h2');
      expect(r.ops, ['enable:h1:false', 'del:h2']);
      expect(c.read(p).items.map((x) => x['id']), ['h1']);
      expect(c.read(p).operatingId, isNull);
    });
    test('stale response from a superseded refresh is dropped', () async {
      final r = FakeRepo();
      final first = Completer<List<Json>>();
      r.gate = first;
      final c = mk(r);
      final p = hooksProvider(const ResourceArg(ws));
      c.listen(p, (_, __) {});
      await pump();
      r.gate = null;
      r.items = [{'id': 'fresh'}];
      await c.read(p.notifier).refresh();
      first.complete([{'id': 'stale'}]);
      await pump();
      expect(c.read(p).items.map((x) => x['id']), ['fresh']);
    });
    test('workspace switch = separate instance (no cross-workspace leakage)', () async {
      final r = FakeRepo()..items = [{'id': 'x'}];
      final c = mk(r);
      c.listen(hooksProvider(const ResourceArg(ws)), (_, __) {});
      c.listen(hooksProvider(const ResourceArg(WorkspaceKey('/other'))), (_, __) {});
      await pump();
      await pump();
      expect(r.listCalls, 2);
    });
    test('mcp: six provider triples collapse to addServer(source)', () async {
      final r = FakeRepo();
      final c = mk(r);
      final p = mcpServersProvider(const ResourceArg(ws));
      c.listen(p, (_, __) {});
      await pump();
      await c.read(p.notifier).addServer(McpSource.claudeCli, {'name': 's'});
      await c.read(p.notifier).addServer(McpSource.openCode, {'name': 't'});
      expect(r.ops, ['create:claudeCli', 'create:openCode']);
    });
    test('failed mutation sets error and rethrows, operatingId cleared', () async {
      final r = _Failing();
      final c = ProviderContainer(overrides: [hooksRepositoryProvider.overrideWithValue(r)]);
      final p = hooksProvider(const ResourceArg(ws));
      c.listen(p, (_, __) {});
      await pump();
      await expectLater(c.read(p.notifier).setEnabled('h', true), throwsA(isA<StateError>()));
      expect(c.read(p).error, isNotNull);
      expect(c.read(p).operatingId, isNull);
    });
  });

  group('misc', () {
    test('highspeed derived from rows', () {
      final m = highspeedFromRows([
        {'kind': 'turnFooter', 'commandId': 'c', 'outputTokens': 500, 'durationMs': 5000},
        {'kind': 'assistantText'},
      ]);
      expect(m['c']!.tps, 100);
    });
    test('prompt history dedupes, caps, ignores blanks', () {
      final h = PromptHistory(PrefsRepository(MemoryKvStore()));
      h.push('s', 'a');
      h.push('s', 'b');
      h.push('s', 'a');
      h.push('s', '  ');
      expect(h.read('s'), ['b', 'a']);
      for (var i = 0; i < 150; i++) {
        h.push('s', 'p$i');
      }
      expect(h.read('s').length, PromptHistory.maxEntries);
    });
  });
}

class _Failing extends FakeRepo {
  @override
  Future<void> setEnabled(WorkspaceKey k, String s, String id, bool e) async => throw StateError('nope');
}
