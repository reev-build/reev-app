import 'dart:async';

import 'package:reev_state/reev_state.dart';
import 'package:riverpod/riverpod.dart';
import 'package:test/test.dart';

import 'fakes.dart';

const ws = WorkspaceKey('/w');
const ws2 = WorkspaceKey('/other');

class FakeTaskSource implements TaskListSource {
  List<TaskMeta> all = [];
  int calls = 0;
  Object? error;
  @override
  Future<TaskPage> fetch(TaskListDescriptor d, {required int offset, required int limit}) async {
    calls++;
    if (error != null) throw error!;
    final slice = all.skip(offset).take(limit).toList();
    return TaskPage(slice, total: all.length, hasMore: offset + slice.length < all.length);
  }
}

TaskMeta tm(String id, {bool pinned = false, bool archived = false, int? unread}) =>
    {'taskId': id, 'title': 't$id', 'pinned': pinned, 'archived': archived, 'unreadAt': unread};

void main() {
  group('workspace key', () {
    test('value equality and identity distinction', () {
      expect(const WorkspaceKey('/a'), const WorkspaceKey('/a'));
      expect(const WorkspaceKey('/a', identity: 'x') == const WorkspaceKey('/a'), isFalse);
      expect({const WorkspaceKey('/a'): 1}[const WorkspaceKey('/a')], 1);
    });
  });

  group('nav history', () {
    test('push/back/forward, collapse duplicates, truncates forward branch', () {
      var h = const NavHistory();
      h = h.push(const TaskNavEntry('/w', 'a')).push(const TaskNavEntry('/w', 'b')).push(const TaskNavEntry('/w', 'b'));
      expect(h.entries.length, 2);
      final r = h.back()!;
      expect((r.$2 as TaskNavEntry).taskId, 'a');
      h = r.$1.push(const TaskNavEntry('/w', 'c'));
      expect(h.entries.map((e) => (e as TaskNavEntry).taskId), ['a', 'c']);
      expect(h.canGoForward, isFalse);
    });
    test('max 50 entries', () {
      var h = const NavHistory();
      for (var i = 0; i < 80; i++) {
        h = h.push(TaskNavEntry('/w', 't$i'));
      }
      expect(h.entries.length, 50);
      expect((h.current as TaskNavEntry).taskId, 't79');
    });
    test('removeTask keeps cursor on surviving current entry', () {
      var h = const NavHistory();
      for (final t in ['a', 'b', 'c']) {
        h = h.push(TaskNavEntry('/w', t));
      }
      h = h.removeTask('a');
      expect((h.current as TaskNavEntry).taskId, 'c');
      expect(h.entries.length, 2);
      h = h.removeTask('c'); // current removed
      expect((h.current as TaskNavEntry).taskId, 'b');
      expect(h.removeTask('b').entries, isEmpty);
    });
    test('activeTask pushes to history', () {
      final c = ProviderContainer();
      c.read(activeTaskProvider(ws).notifier).set('t1');
      c.read(activeTaskProvider(ws).notifier).set('t2');
      c.read(activeTaskProvider(ws).notifier).set('t2');
      expect(c.read(taskNavHistoryProvider).entries.length, 2);
      final back = c.read(taskNavHistoryProvider.notifier).goBack() as TaskNavEntry;
      expect(back.taskId, 't1');
    });
  });

  group('pending interventions', () {
    test('FIFO, dedupe by requestId, draft dies with request', () {
      final c = ProviderContainer();
      final n = c.read(pendingInterventionsProvider(ws).notifier);
      n.addPermission('t1', {'requestId': 'p1'});
      n.addPermission('t1', {'requestId': 'p1'});
      n.addPermission('t1', {'requestId': 'p2'});
      expect(c.read(pendingInterventionsProvider(ws)).headPermission('t1')!['requestId'], 'p1');
      n.removePermission('t1', 'p1');
      expect(c.read(pendingInterventionsProvider(ws)).headPermission('t1')!['requestId'], 'p2');
      n.removePermission('t1', 'p2');
      expect(c.read(pendingInterventionsProvider(ws)).permissions.containsKey('t1'), isFalse);
      n.addElicitation('t1', {'requestId': 'e1'});
      n.setElicitationDraft('e1', {'questionIndex': 1});
      n.removeElicitation('t1', 'e1');
      expect(c.read(pendingInterventionsProvider(ws)).elicitationDrafts, isEmpty);
    });
    test('clearTask drops all its requests and drafts; other workspace isolated', () {
      final c = ProviderContainer();
      final n = c.read(pendingInterventionsProvider(ws).notifier);
      n.addPermission('t1', {'requestId': 'p1'});
      n.addElicitation('t1', {'requestId': 'e1'});
      n.setElicitationDraft('e1', {});
      c.read(pendingInterventionsProvider(ws2).notifier).addPermission('t1', {'requestId': 'z'});
      n.clearTask('t1');
      expect(c.read(pendingInterventionsProvider(ws)).totalPending, 0);
      expect(c.read(pendingInterventionsProvider(ws2)).totalPending, 1);
    });
  });

  group('task runtime', () {
    test('model switch guarded by request id', () {
      final c = ProviderContainer();
      final k = TaskKey(ws, 't');
      final n = c.read(taskRuntimeProvider(k).notifier);
      c.listen(taskRuntimeProvider(k), (_, __) {});
      n.startModelSwitch('r1');
      n.updateModelSwitchStage('stale', 'applying');
      expect(c.read(taskRuntimeProvider(k)).modelSwitchStage, 'requested');
      n.updateModelSwitchStage('r1', 'applying');
      n.finishModelSwitch('r2');
      expect(c.read(taskRuntimeProvider(k)).modelSwitchPending, isTrue);
      n.finishModelSwitch('r1');
      expect(c.read(taskRuntimeProvider(k)).modelSwitchPending, isFalse);
    });
    test('usage fraction clamps', () {
      expect(const TaskUsage(used: 150, size: 100).fraction, 1.0);
      expect(const TaskUsage(used: 10, size: 0).fraction, 0.0);
    });
    test('composer command bus delivers one-shot events', () async {
      final c = ProviderContainer();
      final bus = c.read(composerCommandBusProvider);
      final got = <String>[];
      final sub = bus.inserts.listen((i) => got.add(i.text));
      bus.requestInsert(const ComposerInsert('hi'));
      await pump();
      expect(got, ['hi']);
      await sub.cancel();
    });
  });

  group('task list', () {
    late FakeTaskSource src;
    late MemoryKvStore kv;
    ProviderContainer mk() => ProviderContainer(overrides: [
          taskListSourceProvider.overrideWithValue(src),
          kvStoreProvider.overrideWithValue(kv),
        ]);
    setUp(() {
      src = FakeTaskSource()..all = [for (var i = 0; i < 120; i++) tm('$i')];
      kv = MemoryKvStore();
    });

    test('loads first page then pages without duplicates; no truncation', () async {
      final c = mk();
      final d = TaskListDescriptor(ws);
      final first = await c.read(taskListProvider(d).future);
      expect(first.keys.length, 50);
      expect(first.total, 120);
      final n = c.read(taskListProvider(d).notifier);
      await n.loadMore();
      await n.loadMore();
      final s = c.read(taskListProvider(d)).value!;
      expect(s.keys.length, 120);
      expect(s.keys.toSet().length, 120);
      expect(s.hasMore, isFalse);
      await n.loadMore(); // no-op at end
      expect(src.calls, 3);
    });

    test('cold start shows snapshot cache before network answers', () async {
      final c1 = mk();
      await c1.read(taskListProvider(TaskListDescriptor(ws)).future);
      c1.dispose();
      final slow = Completer<TaskPage>();
      final c2 = ProviderContainer(overrides: [
        taskListSourceProvider.overrideWithValue(_Slow(slow.future)),
        kvStoreProvider.overrideWithValue(kv),
      ]);
      final d = TaskListDescriptor(ws);
      c2.listen(taskListProvider(d), (_, __) {});
      await pump();
      final v = c2.read(taskListProvider(d)).value!;
      expect(v.fromSnapshotCache, isTrue);
      expect(v.keys.length, 50);
      slow.complete(TaskPage([tm('0')], total: 1));
      await c2.read(taskListProvider(d).future);
      expect(c2.read(taskListProvider(d)).value!.keys.length, 1);
    });

    test('refresh failure surfaces error', () async {
      final c = mk();
      final d = TaskListDescriptor(ws);
      await c.read(taskListProvider(d).future);
      src.error = StateError('offline');
      await c.read(taskListProvider(d).notifier).refresh();
      expect(c.read(taskListProvider(d)).hasError, isTrue);
    });

    test('mutation: archive removes from active list; rollback on failure', () async {
      final c = mk();
      final d = TaskListDescriptor(ws);
      await c.read(taskListProvider(d).future);
      final n = c.read(taskListProvider(d).notifier);
      await n.applyMutation('3', (m) => {...m, 'archived': true}, () async {});
      expect(c.read(taskListProvider(d)).value!.keys.contains(taskEntityKey('/w', '3')), isFalse);
      expect(c.read(taskListProvider(d)).value!.total, 119);
      await expectLater(
          n.applyMutation('4', (m) => {...m, 'archived': true}, () async => throw StateError('rpc')),
          throwsStateError);
      expect(c.read(taskListProvider(d)).value!.keys.contains(taskEntityKey('/w', '4')), isTrue);
      expect(c.read(taskMetaProvider).byKey[taskEntityKey('/w', '4')]!['archived'], false);
    });

    test('unread overlay survives list refresh; reconcile + rollback', () async {
      final c = mk();
      final d = TaskListDescriptor(ws);
      await c.read(taskListProvider(d).future);
      final meta = c.read(taskMetaProvider.notifier);
      final k = taskEntityKey('/w', '1');
      meta.setUnreadOverlay(k, 99);
      await c.read(taskListProvider(d).notifier).refresh();
      expect(c.read(taskMetaProvider).isUnread(k), isTrue, reason: 'refresh must not wipe overlay');
      meta.reconcileUnread(k, null); // server says read: mismatch, overlay stays
      expect(c.read(taskMetaProvider).isUnread(k), isTrue);
      meta.reconcileUnread(k, 5); // server caught up
      expect(c.read(taskMetaProvider).unreadOverlay.containsKey(k), isFalse);
      meta.setUnreadOverlay(k, null);
      expect(c.read(taskMetaProvider).isUnread(k), isFalse);
      meta.rollbackUnread(k, hadOverlay: false);
      expect(c.read(taskMetaProvider).unreadOverlay.containsKey(k), isFalse);
    });

    test('removeTask drops from list and meta', () async {
      final c = mk();
      final d = TaskListDescriptor(ws);
      await c.read(taskListProvider(d).future);
      c.read(taskListProvider(d).notifier).removeTask('7');
      expect(c.read(taskMetaProvider).byKey.containsKey(taskEntityKey('/w', '7')), isFalse);
      expect(c.read(taskListProvider(d)).value!.total, 119);
    });
  });

  group('tabs', () {
    ProviderContainer mk(MemoryKvStore kv) => ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
    test('ensure reuses; close picks neighbor; settings tab last', () {
      final c = mk(MemoryKvStore());
      final n = c.read(tabsProvider.notifier);
      final a = n.ensureWorkspaceTab('/a');
      expect(n.ensureWorkspaceTab('/a'), a);
      final b = n.addTab('/b');
      n.openSettingsTab();
      n.reorderWorkspaceTabs(1, 0);
      expect(c.read(tabsProvider).tabs.last.isSettings, isTrue);
      expect(c.read(tabsProvider).tabs.first.workspacePath, '/b');
      n.activateTab(b);
      n.closeTab(b);
      expect(c.read(tabsProvider).lastClosed, '/b');
      expect(c.read(tabsProvider).activeTabId, isNotNull);
    });
    test('restore sanitizes garbage, dedupes, marks vanished dirs', () {
      final kv = MemoryKvStore();
      kv.setItem('zcode-tabs-restore:v1',
          '{"version":1,"activeIndex":9,"tabs":["/a","/a",42,{"workspacePath":""},{"workspacePath":"/gone"}]}');
      final c = mk(kv);
      c.read(tabsProvider.notifier).restore(pathExists: (p) => p != '/gone');
      final t = c.read(tabsProvider).tabs;
      expect(t.map((e) => e.workspacePath), ['/a', '/gone']);
      expect(t[1].availability, 'unavailable-local-directory');
      expect(c.read(tabsProvider).activeTabId, t.first.id, reason: 'bad activeIndex falls back to 0');
    });
    test('restore ignores corrupt/old-version payloads', () {
      final kv = MemoryKvStore()..setItem('zcode-tabs-restore:v1', 'garbage');
      final c = mk(kv);
      c.read(tabsProvider.notifier).restore();
      expect(c.read(tabsProvider).tabs, isEmpty);
    });
    test('workspace expansion persists', () {
      final kv = MemoryKvStore();
      mk(kv).read(tabsProvider.notifier).toggleExpanded('/a');
      expect(mk(kv).read(tabsProvider).expanded, {'/a'});
    });
  });

  group('pane layout', () {
    test('split/bind/persist/restore, invalid layout rejected', () {
      final kv = MemoryKvStore();
      final c = ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
      final n = c.read(paneLayoutProvider.notifier);
      n.bindSession('p1', 's1');
      n.split('p1', 'horizontal', 'p2');
      expect(c.read(paneLayoutProvider).focusedPaneId, 'p2');
      final c2 = ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
      final s = c2.read(paneLayoutProvider);
      expect(s.restoredUnvalidated, isTrue);
      expect(paneLeaves(s.root).map((l) => l.paneId), ['p1', 'p2']);
      kv.setItem('zcode-v4-pane-layout:v2', '{"version":2,"root":{"t":"split","axis":"diagonal"}}');
      final c3 = ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
      expect(paneLeaves(c3.read(paneLayoutProvider).root).length, 1);
      kv.setItem('zcode-v4-pane-layout:v2',
          '{"version":2,"root":{"t":"split","axis":"horizontal","ratio":0.5,"a":{"t":"leaf","id":"x"},"b":{"t":"leaf","id":"x"}}}');
      final c4 = ProviderContainer(overrides: [kvStoreProvider.overrideWithValue(kv)]);
      expect(paneLeaves(c4.read(paneLayoutProvider).root).length, 1, reason: 'duplicate pane ids rejected');
    });
  });
}

class _Slow implements TaskListSource {
  _Slow(this.f);
  final Future<TaskPage> f;
  @override
  Future<TaskPage> fetch(TaskListDescriptor d, {required int offset, required int limit}) => f;
}
