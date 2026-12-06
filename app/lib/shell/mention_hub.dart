import 'dart:async';
import 'dart:ui' show Locale;

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import '../screens/active_composer_base.dart';
import 'app_state.dart';
import 'host_services.dart';

/// Hub-backed mention/slash sources, per the services-lane audit (Main
/// 2026-12-02). Channel/command names ride the app's HostRpc as
/// `host/<channel>/<command>` with a single object argument:
///
/// - A1 sessions: `project readTree {includeDeleted:true}`; invalidation
///   broadcast `state:projects`.
/// - A2 files: `file searchWorkspaceFiles {rootPath, query, limit?,
///   workspaceIdentity?, refresh?}` -> plain array
///   [{name, path, relativePath, type}] (files lane confirmed).
/// - B1 plugins: `plugin-management getPluginReferenceCatalog
///   {workspacePath, workspaceIdentity?}`; invalidation broadcast
///   `state:agent-runtime-restarted` (extensions delta-22).
/// - B2 skills: `skills list {workspacePath?}` -> {skills, diagnostics};
///   same-name skills fold by scope workspace > plugin > user > builtin.
/// - B3 subagents: `subagents list {workspacePath, workspaceIdentity?}` ->
///   {agents, userAgents, pluginAgents, capability, diagnostics}; entries are
///   agent definitions with id/name/description/enabled. This used to be
///   recorded here as `session-service listSubagents`, a channel no registry
///   serves, which is why the @ popup had no subagents.
/// - B4 slash catalog: `commands listAll {workspacePath?, includeDisabled?,
///   includeRuntime?}` (includeRuntime defaults true; runtime entries have
///   source:"runtime", name with a leading "/", argumentHint); invalidation
///   broadcast `state:runtime-commands`. Untrusted entries are dropped
///   (fail closed).
/// - B5 whiteboards: device-local store (see whiteboard_store.dart), no hub
///   method.

/// Broadcast events arrive as `broadcast/onMessage` with the payload channel
/// carrying the full name (`state:projects`, Main 2026-12-02, pinned wire
/// shape). The bare-name and split {channel, event} forms stay accepted as
/// belt and braces.
bool isHubBroadcastEvent(ReevEvent e, String channel, String event) {
  if (e.name == '$channel:$event') return true;
  final p = e.payload;
  if (p is! Map) return false;
  if (e.name == 'broadcast/onMessage' && p['channel'] == '$channel:$event') {
    return true;
  }
  return p['channel'] == channel && p['event'] == event;
}

Map<String, dynamic> _scopeParams(WorkspaceKey ws) => {
      'workspacePath': ws.path,
      if (ws.identity.isNotEmpty) 'workspaceIdentity': ws.identity,
    };

Map<String, dynamic> _map(Object? o) =>
    o is Map ? o.cast<String, dynamic>() : const {};
List<Map<String, dynamic>> _maps(Object? o) =>
    o is List ? [for (final e in o) _map(e)] : const [];

/// A1: project readTree {includeDeleted:true} -> session entries scoped to
/// the current workspace (original `@` scope). Label strips the leading
/// `#sess_<id>` prefix; description is the project name or workspace base.
Future<List<MentionEntry>> fetchHubSessions(
    HostRpc rpc, WorkspaceKey ws) async {
  final res = _map(await rpc('host/project/readTree', const {
    'args': [
      {'includeDeleted': true},
    ],
  }));
  final projects = {
    for (final p in _maps(res['projects'])) '${p['id']}': '${p['name'] ?? ''}'
  };
  final base = ws.path.split(RegExp(r'[\\/]')).where((s) => s.isNotEmpty);
  final wsLabel = base.isEmpty ? ws.path : base.last;
  final tasks = [
    for (final t in _maps(res['tasks']))
      if ('${t['workspacePath'] ?? ''}' == ws.path) t,
  ];
  int ts(Map<String, dynamic> t, String k) => (t[k] as num?)?.toInt() ?? 0;
  tasks.sort((a, b) {
    final u = ts(b, 'updatedAt').compareTo(ts(a, 'updatedAt'));
    if (u != 0) return u;
    final c = ts(b, 'createdAt').compareTo(ts(a, 'createdAt'));
    if (c != 0) return c;
    return '${a['title']}'.compareTo('${b['title']}');
  });
  return [
    for (final t in tasks)
      if ('${t['taskId'] ?? ''}'.isNotEmpty)
        MentionEntry(
          '${t['taskId']}',
          _sessionLabel('${t['title'] ?? ''}'),
          description:
              projects['${t['projectId'] ?? ''}']?.isNotEmpty == true
                  ? projects['${t['projectId']}']!
                  : wsLabel,
        ),
  ];
}

String _sessionLabel(String title) {
  final s = title.replaceFirst(RegExp(r'^#sess_[a-zA-Z0-9._-]+\s*'), '').trim();
  return s.isEmpty ? 'Untitled session' : s;
}

/// B1: plugin-management getPluginReferenceCatalog. Disabled plugins are not
/// candidates; entries with manifest conflicts stay visible but
/// non-selectable (fail closed) with a localized reason.
Future<List<MentionEntry>> fetchHubPlugins(
    HostRpc rpc, WorkspaceKey ws, ReevL10n l10n) async {
  final res = await rpc('host/plugin-management/getPluginReferenceCatalog',
      _scopeParams(ws));
  final entries = _maps(res is Map ? res['entries'] ?? res['plugins'] : res);
  return [
    for (final e in entries)
      if ('${e['pluginId'] ?? ''}'.isNotEmpty && e['enabled'] != false)
        MentionEntry(
          '${e['pluginId']}',
          '${e['name'] ?? e['displayName'] ?? e['pluginId']}',
          description: '${e['description'] ?? ''}',
          disabledReason:
              (e['conflictingPluginIds'] as List?)?.isNotEmpty == true
                  ? l10n.chatMentionPluginsConflict
                  : null,
        ),
  ];
}

/// B3: the `subagents` channel (agent definitions: built-in, user, workspace,
/// plugin). The `agents` key is the served envelope; `subagents` and `items`
/// are tolerated older spellings.
Future<List<MentionEntry>> fetchHubSubagents(
    HostRpc rpc, WorkspaceKey ws) async {
  final res = await rpc('host/subagents/list', _scopeParams(ws));
  final entries =
      _maps(res is Map ? res['subagents'] ?? res['items'] ?? res['agents'] : res);
  return [
    for (final e in entries)
      if ('${e['name'] ?? ''}'.isNotEmpty)
        MentionEntry('${e['id'] ?? e['name']}', '${e['name']}',
            description: '${e['description'] ?? ''}'),
  ];
}

/// A2: file searchWorkspaceFiles. Result is a plain array (empty when
/// limit=0); returns relativePath, retries once with refresh:true on empty.
Future<List<FileHit>> hubSearchFiles(HostRpc rpc, String rootPath, String query,
    {String? workspaceIdentity, int limit = 1000}) async {
  Future<List<FileHit>> run(bool refresh) async {
    final res = await rpc('host/file/searchWorkspaceFiles', {
      'rootPath': rootPath,
      'query': query,
      'limit': limit,
      if (workspaceIdentity != null && workspaceIdentity.isNotEmpty)
        'workspaceIdentity': workspaceIdentity,
      if (refresh) 'refresh': true,
    });
    final seen = <String>{};
    return [
      for (final h in _maps(res))
        if (seen.add('${h['path'] ?? ''}'))
          FileHit('${h['relativePath'] ?? h['path']}',
              isDirectory: h['type'] == 'directory'),
    ];
  }

  final first = await run(false);
  return first.isNotEmpty ? first : run(true);
}

/// ComposerPort wrapper that routes file search to the hub `file` channel;
/// everything else delegates to the WS command-channel port.
class HubSearchComposerPort implements ComposerPort {
  HubSearchComposerPort(this._inner, this._rpc, this._identity);
  final ComposerPort _inner;
  final HostRpc? Function()? _rpc;
  final String? Function()? _identity;

  @override
  Future<List<FileHit>> searchFiles(String workspacePath, String query) {
    final rpc = _rpc?.call();
    if (rpc == null) return _inner.searchFiles(workspacePath, query);
    return hubSearchFiles(rpc, workspacePath, query,
        workspaceIdentity: _identity?.call());
  }

  @override
  String newCommandId() => _inner.newCommandId();
  @override
  Future<SendResult> sendText(SendTextRequest r) => _inner.sendText(r);
  @override
  Future<void> stop(String sessionId) => _inner.stop(sessionId);
  @override
  Future<String> uploadAttachment(
          String id, String name, void Function(double) onProgress) =>
      _inner.uploadAttachment(id, name, onProgress);
}

/// B2: skills list -> slash entries (kind 'skill', with path), same-name
/// folded by scope priority workspace > plugin > user > builtin.
Future<List<Map<String, dynamic>>> fetchHubSkills(
    HostRpc rpc, WorkspaceKey ws) async {
  final res = _map(await rpc('host/skills/list', _scopeParams(ws)));
  final rank = {'workspace': 0, 'plugin': 1, 'user': 2, 'builtin': 3};
  final skills = _maps(res['skills']);
  final byName = <String, Map<String, dynamic>>{};
  for (final s in skills) {
    final name = '${s['name'] ?? ''}';
    if (name.isEmpty) continue;
    final cur = byName[name];
    if (cur == null ||
        (rank['${s['scope']}'] ?? 3) < (rank['${cur['scope']}'] ?? 3)) {
      byName[name] = s;
    }
  }
  return [
    for (final s in byName.values)
      {
        'name': '${s['name']}',
        'description': '${s['description'] ?? ''}',
        'kind': 'skill',
        if (s['path'] != null) 'path': '${s['path']}',
      },
  ];
}

/// B4: commands listAll (workspace/user/plugin/skill/runtime merged) +
/// B2 skills folded by scope. Skill entries from skills/list win over the
/// listAll skill entries (they carry path + scope folding). Runtime entries
/// carry a leading "/" in name; it is stripped here.
Future<List<Map<String, dynamic>>> fetchHubSlashCatalog(
    HostRpc rpc, WorkspaceKey ws) async {
  final raw = await rpc('host/commands/listAll', {
    ..._scopeParams(ws),
    'includeDisabled': false,
    'includeRuntime': true,
  });
  final entries = _maps(raw is Map ? raw['commands'] ?? raw['entries'] : raw);
  final skills = await fetchHubSkills(rpc, ws);
  final skillNames = {for (final s in skills) '${s['name']}'};
  final out = <Map<String, dynamic>>[];
  for (final e in entries) {
    if (e['untrusted'] == true) continue; // fail closed
    var name = '${e['name'] ?? ''}';
    if (name.startsWith('/')) name = name.substring(1);
    if (name.isEmpty) continue;
    final kind = '${e['kind'] ?? e['source'] ?? ''}';
    if (kind == 'skill' && skillNames.contains(name)) continue; // B2 wins
    out.add({
      'name': name,
      'description': '${e['description'] ?? ''}',
      if (e['argumentHint'] != null) 'inputHint': '${e['argumentHint']}',
      if (e['inputHint'] != null) 'inputHint': '${e['inputHint']}',
      if (kind == 'skill' || kind == 'subagent') 'kind': kind,
      if (e['filePath'] != null) 'path': '${e['filePath']}',
      if (e['path'] != null) 'path': '${e['path']}',
    });
  }
  out.addAll(skills);
  return out;
}

/// Live mention catalog for the composer: hub-backed when a WS transport is
/// connected (A1/B1/B3), sessions-index fallback otherwise (tests, fixtures,
/// offline). Re-fetches the affected group on hub broadcasts.
class HubMentionCatalog extends Notifier<MentionCatalog> {
  StreamSubscription<ReevEvent>? _sub;
  HostRpc? _rpc;
  WorkspaceKey? _ws;

  @override
  MentionCatalog build() {
    final base = ref.watch(activeComposerBaseProvider);
    _rpc = ref.watch(hostRpcProvider);
    _ws = base?.workspace;
    final fallback = _sessionsFromIndex();
    if (_rpc == null || _ws == null) return fallback;
    final t = ref.watch(conversationTransportProvider);
    if (t is ReevWsConversationTransport) {
      _sub?.cancel();
      _sub = t.client.events.listen(_onEvent);
      ref.onDispose(() => _sub?.cancel());
    }
    unawaited(_refresh());
    return fallback;
  }

  MentionCatalog _sessionsFromIndex() {
    try {
      final base = ref.watch(activeComposerBaseProvider);
      if (base == null) return const MentionCatalog();
      final idx = ref.watch(sessionsIndexProvider(base.workspace));
      return MentionCatalog(sessions: [
        for (final s in idx.ordered)
          if ('${s['title'] ?? ''}'.isNotEmpty)
            MentionEntry('${s['sessionId']}', '${s['title']}'),
      ]);
    } on UnimplementedError {
      // Tests/fixtures without a sessions-index transport.
      return const MentionCatalog();
    }
  }

  void _onEvent(ReevEvent e) {
    if (isHubBroadcastEvent(e, 'state', 'projects')) {
      _refresh(sessions: true);
    } else if (isHubBroadcastEvent(e, 'state', 'agent-runtime-restarted')) {
      _refresh(plugins: true, subagents: true);
    }
  }

  ReevL10n get _l10n {
    final code = ref.read(localeProvider).languageCode;
    return lookupReevL10n(code == 'ar' ? const Locale('ar') : const Locale('en'));
  }

  Future<void> _refresh(
      {bool sessions = true, bool plugins = true, bool subagents = true}) async {
    final rpc = _rpc;
    final ws = _ws;
    if (rpc == null || ws == null) return;
    final prev = state;
    var s = prev.sessions, p = prev.plugins, a = prev.subagents;
    try {
      final results = await Future.wait([
        if (sessions) fetchHubSessions(rpc, ws) else Future.value(s),
        if (plugins) fetchHubPlugins(rpc, ws, _l10n) else Future.value(p),
        if (subagents) fetchHubSubagents(rpc, ws) else Future.value(a),
      ]);
      s = results[0];
      p = results[1];
      a = results[2];
    } catch (_) {
      // Hub unreachable / method missing: keep the previous catalog.
      return;
    }
    if (rpc == _rpc && ws == _ws) {
      state = MentionCatalog(plugins: p, sessions: s, subagents: a);
    }
  }

}

final hubMentionCatalogProvider =
    NotifierProvider<HubMentionCatalog, MentionCatalog>(HubMentionCatalog.new);

/// B4/B2 slash catalog: fetches commands listAll + skills list once a hub is
/// connected and on `state:runtime-commands` / `state:agent-runtime-restarted`
/// broadcasts, writing the merged catalog into the workspace config (the
/// composer reads it via workspaceConfigProvider). Watch this from the app
/// shell so the fetch actually runs.
final hubSlashCatalogBootstrapProvider = Provider<void>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  if (rpc == null || ws == null) return;
  Future<void> fetch() async {
    try {
      final cmds = await fetchHubSlashCatalog(rpc, ws);
      ref.read(workspaceConfigProvider(ws).notifier).setSlashCommands(cmds);
    } catch (_) {
      // Hub unreachable / method missing: keep the previous catalog.
    }
  }

  try {
    final t = ref.watch(conversationTransportProvider);
    if (t is ReevWsConversationTransport) {
      final sub = t.client.events.listen((e) {
        if (isHubBroadcastEvent(e, 'state', 'runtime-commands') ||
            isHubBroadcastEvent(e, 'state', 'agent-runtime-restarted')) {
          unawaited(fetch());
        }
      });
      ref.onDispose(sub.cancel);
    }
  } on UnimplementedError {
    // Tests/fixtures without a WS transport.
  }
  unawaited(fetch());
});
