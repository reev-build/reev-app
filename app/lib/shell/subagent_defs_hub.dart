import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'host_services.dart';

/// Subagent DEFINITIONS for the settings Subagents page (host/subagents:
/// list, createAgent, updateAgent, deleteAgent, setEnabled). Not the live
/// run list (subagents_hub.dart, host/subagent-runs). The hub returns the
/// built-in profiles (general-purpose, Explore) first, so the page is never
/// empty. Plugin-provided agents are left out of this page for now.
final subagentDefsProvider = FutureProvider<List<SubagentItem>?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  final res = await rpc('host/subagents/list', {
    if (ws != null) 'workspacePath': ws.path,
  });
  final rows = res is Map && res['agents'] is List
      ? res['agents'] as List
      : const [];
  final out = <SubagentItem>[];
  for (final e in rows) {
    if (e is! Map) continue;
    final scope = '${e['scope'] ?? e['source'] ?? 'user'}';
    if (scope == 'plugin' || '${e['source']}' == 'plugin') continue;
    final tools = e['tools'] is List
        ? [for (final t in e['tools'] as List) '$t']
        : null;
    final all = tools == null || tools.isEmpty || tools.contains('*');
    final desc = '${e['description'] ?? ''}';
    out.add(
      SubagentItem(
        id: '${e['id'] ?? ''}',
        path: e['path'] as String?,
        name: '${e['name'] ?? ''}',
        description: desc.isEmpty ? null : desc,
        color: e['color'] as String?,
        systemPrompt: '${e['systemPrompt'] ?? ''}',
        tools: all ? null : tools,
        toolsCount: all ? null : tools.length,
        injectAgentsMd: e['injectAgentsMd'] != false,
        builtIn: scope == 'built-in',
        scopeIsWorkspace: scope == 'workspace',
        enabled: e['enabled'] != false,
        extra: {
          for (final k in _extraKeys)
            if (e[k] != null) k: e[k],
        },
      ),
    );
  }
  return out;
});

const _extraKeys = [
  'model',
  'disallowedTools',
  'skills',
  'permissionMode',
  'maxTurns',
  'background',
];

Map<String, Object?> _config(SubagentItem n) => {
  ...n.extra,
  'name': n.name,
  'description': n.description ?? '',
  'systemPrompt': n.systemPrompt,
  if (n.color != null) 'color': n.color,
  if (n.tools != null) 'tools': n.tools,
  'injectAgentsMd': n.injectAgentsMd,
};

String _msg(Object e) {
  final s = '$e';
  final m = RegExp(r'message: ([^,}]+)').firstMatch(s);
  return m?.group(1) ?? s;
}

/// Returns an error text, or null on success.
Future<String?> saveSubagent(
  WidgetRef ref,
  SubagentItem? editing,
  SubagentItem next,
) async {
  final rpc = ref.read(hostRpcProvider);
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  if (rpc == null) return 'offline';
  if (next.scopeIsWorkspace && ws == null) return 'workspace';
  try {
    await rpc(editing == null ? 'host/subagents/createAgent' : 'host/subagents/updateAgent', {
      if (editing != null) 'agentId': editing.id,
      if (editing != null) 'oldFilePath': editing.path,
      'config': _config(next),
      'provider': 'zcode',
      'scope': next.scopeIsWorkspace ? 'workspace' : 'user',
      if (ws != null) 'workspacePath': ws.path,
    });
    ref.invalidate(subagentDefsProvider);
    return null;
  } catch (e) {
    return _msg(e);
  }
}

Future<String?> deleteSubagent(WidgetRef ref, SubagentItem item) async {
  final rpc = ref.read(hostRpcProvider);
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  if (rpc == null || item.path == null) return 'offline';
  try {
    await rpc('host/subagents/deleteAgent', {
      'agentId': item.id,
      'filePath': item.path,
      if (ws != null) 'workspacePath': ws.path,
    });
    ref.invalidate(subagentDefsProvider);
    return null;
  } catch (e) {
    return _msg(e);
  }
}

Future<bool> setSubagentEnabled(
  WidgetRef ref,
  SubagentItem item,
  bool enabled,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null || item.id == null) return false;
  try {
    await rpc('host/subagents/setEnabled', {
      'agentId': item.id,
      'enabled': enabled,
    });
    return true;
  } catch (_) {
    return false;
  }
}
