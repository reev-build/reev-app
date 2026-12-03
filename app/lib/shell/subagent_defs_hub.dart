import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import '../screens/active_composer_base.dart';
import 'host_services.dart';

/// Subagent DEFINITIONS for the settings Subagents page (host/subagents:
/// list, createAgent, updateAgent, deleteAgent, setEnabled). Not the live
/// run list (subagents_hub.dart, host/subagent-runs). The hub returns the
/// built-in profiles (general-purpose, Explore) first, so the page is never
/// empty. Plugin-provided agents are listed read-only (model override only).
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
    final fromPlugin = scope == 'plugin' || '${e['source']}' == 'plugin';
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
        fromPlugin: fromPlugin,
        pluginName: fromPlugin ? e['pluginName'] as String? : null,
        modelSelection: _sel(e['modelSelection']),
        modelOverride: _sel(e['modelSelectionOverride']),
        extra: {
          for (final k in _extraKeys)
            if (e[k] != null) k: e[k],
        },
      ),
    );
  }
  return out;
});

SubagentModelSel? _sel(Object? v) {
  if (v is! Map) return null;
  final p = '${v['providerId'] ?? ''}', m = '${v['modelId'] ?? ''}';
  if (p.isEmpty || m.isEmpty) return null;
  final o = v['options'];
  final r = o is Map ? o['reasoningLevel'] : null;
  return SubagentModelSel(p, m, r is String && r.isNotEmpty ? r : null);
}

/// Models offered by the override control, from the hub model-selection view.
/// Reasoning levels come from config.optionSpecs.reasoningLevel.values on the
/// model entry (verified shape from BE's real getView).
final subagentModelChoicesProvider =
    FutureProvider<List<SubagentModelChoice>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  final r = await rpc('host/model-selection/getView', {'args': []});
  if (r is! Map || r['providers'] is! List) return const [];
  final out = <SubagentModelChoice>[];
  for (final e in r['providers'] as List) {
    if (e is! Map) continue;
    final pid = '${e['providerId'] ?? ''}';
    if (pid.isEmpty) continue;
    final pname = '${e['providerName'] ?? e['templateId'] ?? pid}';
    for (final m in (e['models'] is List ? e['models'] as List : const [])) {
      if (m is! Map) continue;
      final mid = '${m['modelId'] ?? ''}';
      if (mid.isEmpty) continue;
      final cfg = m['config'] is Map ? m['config'] as Map : const {};
      final label = '${cfg['displayName'] ?? ''}';
      // Levels live at config.optionSpecs.reasoningLevel.values (plain id
      // strings, e.g. low/high); no labels or default travel on the wire.
      final specs = cfg['optionSpecs'];
      final rl = specs is Map ? specs['reasoningLevel'] : null;
      final vals = rl is Map && rl['values'] is List
          ? [
              for (final v in rl['values'] as List)
                if (v is String && v.isNotEmpty) v,
            ]
          : const <String>[];
      final levels = [for (final v in vals) (value: v, label: v)];
      // Optional sibling `map`: "low=minimal" (wire value -> display value).
      final rawMap = rl is Map ? rl['map'] : null;
      final levelMap = <String, String>{};
      if (rawMap is String) {
        for (final part in rawMap.split(RegExp(r'[,;\n]'))) {
          final i = part.indexOf('=');
          if (i > 0) {
            final k = part.substring(0, i).trim(), v = part.substring(i + 1).trim();
            if (k.isNotEmpty && v.isNotEmpty) levelMap[k] = v;
          }
        }
      }
      out.add(
        SubagentModelChoice(
          providerId: pid,
          providerName: pname,
          modelId: mid,
          label: label.isEmpty ? mid : label,
          levels: levels,
          levelMap: levelMap,
        ),
      );
    }
  }
  return out;
});

/// Built-in agents are overridden by agentName, plugin agents by their
/// `plugin:` id. A null [sel] clears the override. Returns an error text or null.
Future<String?> setSubagentModelOverride(
  WidgetRef ref,
  SubagentItem item,
  SubagentModelSel? sel,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'offline';
  final selection = sel == null
      ? null
      : {
          'providerId': sel.providerId,
          'modelId': sel.modelId,
          if (sel.reasoningLevel != null)
            'options': {'reasoningLevel': sel.reasoningLevel},
        };
  try {
    if (item.fromPlugin) {
      if (item.id == null) return 'offline';
      await rpc('host/subagents/setPluginAgentModelOverride', {
        'agentId': item.id,
        'modelSelection': selection,
      });
    } else {
      await rpc('host/subagents/setBuiltInModelOverride', {
        'agentName': item.name,
        'modelSelection': selection,
      });
    }
    ref.invalidate(subagentDefsProvider);
    return null;
  } catch (e) {
    return _msg(e);
  }
}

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
