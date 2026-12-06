import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/mention_hub.dart';
import 'package:reev_app/shell/whiteboard_store.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';
import 'dart:ui' show Locale;

HostRpc fakeRpc(Map<String, Object? Function(Map<String, dynamic>)> handlers,
    {List<String>? log}) {
  return (method, params) async {
    log?.add('$method $params');
    final h = handlers[method];
    if (h == null) throw StateError('no handler for $method');
    return h(params);
  };
}

const ws = WorkspaceKey('/repo/app', identity: 'w1');
final l10n = lookupReevL10n(const Locale('en'));

void main() {
  test('isHubBroadcastEvent accepts direct and wrapped forms', () {
    expect(isHubBroadcastEvent(const ReevEvent('state:projects', null), 'state', 'projects'), isTrue);
    // Pinned wire shape: broadcast/onMessage, channel carries the full name.
    expect(
        isHubBroadcastEvent(
            const ReevEvent('broadcast/onMessage', {'channel': 'state:projects'}),
            'state',
            'projects'),
        isTrue);
    expect(
        isHubBroadcastEvent(
            const ReevEvent('broadcast/event', {'channel': 'state', 'event': 'projects'}),
            'state',
            'projects'),
        isTrue);
    expect(isHubBroadcastEvent(const ReevEvent('state:other', null), 'state', 'projects'), isFalse);
    expect(
        isHubBroadcastEvent(
            const ReevEvent('broadcast/event', {'channel': 'state', 'event': 'other'}),
            'state',
            'projects'),
        isFalse);
  });

  test('fetchHubSessions maps readTree tasks, strips #sess_, sorts, scopes', () async {
    final rpc = fakeRpc({
      'host/project/readTree': (p) {
        // params is an argument array (rpc-fixtures project/readTree.json).
        expect(((p['args'] as List).first as Map)['includeDeleted'], isTrue);
        return {
          'projects': [
            {'id': 'p1', 'name': 'Mobile'}
          ],
          'tasks': [
            {
              'taskId': 't1',
              'title': '#sess_t1 Fix login',
              'workspacePath': '/repo/app',
              'projectId': 'p1',
              'updatedAt': 100,
              'createdAt': 50
            },
            {
              'taskId': 't2',
              'title': 'Plain title',
              'workspacePath': '/repo/app',
              'updatedAt': 200,
              'createdAt': 60
            },
            {
              'taskId': 't3',
              'title': 'Other workspace',
              'workspacePath': '/repo/other',
              'updatedAt': 300,
              'createdAt': 70
            },
          ],
        };
      },
    });
    final s = await fetchHubSessions(rpc, ws);
    expect(s.map((e) => e.id), ['t2', 't1']); // updatedAt desc
    expect(s[0].label, 'Plain title');
    expect(s[1].label, 'Fix login');
    expect(s[1].description, 'Mobile'); // project name
    expect(s[0].description, 'app'); // workspace base
  });

  test('fetchHubSessions untitled fallback', () async {
    final rpc = fakeRpc({
      'host/project/readTree': (p) => {
            'tasks': [
              {'taskId': 't', 'title': '#sess_t ', 'workspacePath': '/repo/app'}
            ]
          },
    });
    expect((await fetchHubSessions(rpc, ws)).single.label, 'Untitled session');
  });

  test('fetchHubPlugins drops disabled, marks conflicts non-selectable', () async {
    final rpc = fakeRpc({
      'host/plugin-management/getPluginReferenceCatalog': (p) {
        expect(p['workspacePath'], '/repo/app');
        expect(p['workspaceIdentity'], 'w1');
        return [
          {'pluginId': 'a', 'name': 'Alpha', 'enabled': true, 'description': 'd'},
          {'pluginId': 'b', 'name': 'Beta', 'enabled': false},
          {'pluginId': 'c', 'name': 'Gamma', 'enabled': true, 'conflictingPluginIds': ['a']},
        ];
      },
    });
    final p = await fetchHubPlugins(rpc, ws, l10n);
    expect(p.map((e) => e.id), ['a', 'c']);
    expect(p[0].disabledReason, isNull);
    expect(p[1].disabledReason, l10n.chatMentionPluginsConflict);
    expect(p[1].disabledReason, isNotEmpty);
  });

  // Two names for one capability and only one of them served. This asked
  // `host/session-service/listSubagents`, which no registry has, so the @ popup
  // threw, caught, and kept an empty catalog forever. The host serves
  // `subagents/list` and answers with an `agents` envelope.
  test('fetchHubSubagents asks the served subagents channel and maps agents', () async {
    final log = <String>[];
    final rpc = fakeRpc({
      'host/subagents/list': (p) {
        expect(p['workspacePath'], '/repo/app');
        expect(p['workspaceIdentity'], 'w1');
        return {
          'agents': [
            {'id': 'built-in:researcher', 'name': 'researcher', 'description': 'finds things'},
            {'name': 'coder'},
          ],
        };
      },
    }, log: log);
    final a = await fetchHubSubagents(rpc, ws);
    expect(log.single.split(' ').first, 'host/subagents/list');
    expect(a.map((e) => (e.id, e.label, e.description)),
        [('built-in:researcher', 'researcher', 'finds things'), ('coder', 'coder', '')]);
  });

  test('hubSearchFiles maps plain array, dedupes, retries with refresh on empty', () async {
    var calls = 0;
    final log = <String>[];
    final rpc = fakeRpc({
      'host/file/searchWorkspaceFiles': (p) {
        calls++;
        if (calls == 1) return <dynamic>[];
        return [
          {'name': 'a.dart', 'path': '/repo/app/lib/a.dart', 'relativePath': 'lib/a.dart', 'type': 'file'},
          {'name': 'lib', 'path': '/repo/app/lib', 'relativePath': 'lib', 'type': 'directory'},
          {'name': 'a.dart', 'path': '/repo/app/lib/a.dart', 'relativePath': 'lib/a.dart', 'type': 'file'},
        ];
      },
    }, log: log);
    final hits = await hubSearchFiles(rpc, '/repo/app', 'a', workspaceIdentity: 'w1');
    expect(calls, 2);
    expect(hits.map((h) => (h.path, h.isDirectory)), [('lib/a.dart', false), ('lib', true)]);
    expect(log.last, contains('refresh: true'));
  });

  test('hubSearchFiles no retry when first answer non-empty', () async {
    var calls = 0;
    final rpc = fakeRpc({
      'host/file/searchWorkspaceFiles': (p) {
        calls++;
        return [
          {'name': 'x', 'path': '/r/x', 'relativePath': 'x', 'type': 'file'}
        ];
      },
    });
    expect((await hubSearchFiles(rpc, '/r', 'x')).single.path, 'x');
    expect(calls, 1);
  });

  test('fetchHubSkills folds same-name by scope priority', () async {
    final rpc = fakeRpc({
      'host/skills/list': (p) => {
            'skills': [
              {'name': 'review', 'description': 'builtin', 'scope': 'builtin', 'path': '/b/review.md'},
              {'name': 'review', 'description': 'ws', 'scope': 'workspace', 'path': '/w/review.md'},
              {'name': 'deploy', 'description': 'user', 'scope': 'user'},
            ],
            'diagnostics': <dynamic>[],
          },
    });
    final s = await fetchHubSkills(rpc, ws);
    final review = s.firstWhere((e) => e['name'] == 'review');
    expect(review['description'], 'ws');
    expect(review['path'], '/w/review.md');
    expect(review['kind'], 'skill');
    expect(s.length, 2);
  });

  test('fetchHubSlashCatalog strips /, maps argumentHint, drops untrusted, skills win', () async {
    final rpc = fakeRpc({
      'host/commands/listAll': (p) {
        expect(p['includeDisabled'], isFalse);
        expect(p['includeRuntime'], isTrue);
        return [
          {'name': '/clear', 'description': 'clear it', 'source': 'runtime', 'kind': 'runtime', 'enabled': true, 'untrusted': false},
          {'name': 'review', 'description': 'from listAll', 'kind': 'skill'},
          {'name': 'evil', 'description': 'x', 'untrusted': true},
          {'name': 'plan', 'description': 'plan', 'argumentHint': '<goal>'},
        ];
      },
      'host/skills/list': (p) => {
            'skills': [
              {'name': 'review', 'description': 'folded skill', 'scope': 'workspace', 'path': '/w/review.md'}
            ]
          },
    });
    final c = await fetchHubSlashCatalog(rpc, ws);
    final byName = {for (final e in c) '${e['name']}': e};
    expect(byName.keys, containsAll(['clear', 'review', 'plan']));
    expect(byName.containsKey('evil'), isFalse);
    expect(byName['clear']!['name'], 'clear');
    expect(byName['plan']!['inputHint'], '<goal>');
    expect(byName['review']!['description'], 'folded skill'); // B2 wins over listAll
    expect(byName['review']!['kind'], 'skill');
  });

  test('HubSearchComposerPort delegates to inner when rpc is null', () async {
    final inner = _FakePort();
    final port = HubSearchComposerPort(inner, () => null, () => null);
    await port.searchFiles('/r', 'q');
    expect(inner.searchCalls, 1);
  });

  test('WhiteboardStore round-trip per workspace', () {
    final store = WhiteboardStore(MemoryKvStore());
    expect(store.boards('w1'), isEmpty);
    store.putBoard('w1', const WhiteboardBoard(id: 'b1', name: 'Sketch', updatedAt: 10));
    store.putBoard('w1', const WhiteboardBoard(id: 'b2', name: 'Flow', updatedAt: 20));
    store.putBoard('w2', const WhiteboardBoard(id: 'b9', name: 'Other', updatedAt: 5));
    expect(store.boards('w1').map((b) => b.id), ['b2', 'b1']); // updatedAt desc
    expect(store.boards('w2').single.id, 'b9');
    store.putBoard('w1', const WhiteboardBoard(id: 'b1', name: 'Sketch v2', updatedAt: 30));
    expect(store.boards('w1').map((b) => b.id), ['b1', 'b2']);
    expect(store.boards('w1').first.name, 'Sketch v2');
    store.removeBoard('w1', 'b2');
    expect(store.boards('w1').map((b) => b.id), ['b1']);
    expect(whiteboardWorkspaceKey(ws), 'w1:/repo/app');
    expect(whiteboardWorkspaceKey(const WorkspaceKey('/repo/app')), '/repo/app');
  });
}

class _FakePort implements ComposerPort {
  int searchCalls = 0;
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async {
    searchCalls++;
    return const [];
  }

  @override
  String newCommandId() => 'id';
  @override
  Future<SendResult> sendText(SendTextRequest r) async => const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String sessionId) async {}
  @override
  Future<String> uploadAttachment(String id, String name, void Function(double) onProgress) async => 'ref';
}
