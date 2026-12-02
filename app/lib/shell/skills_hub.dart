import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'services.dart';

/// Live skills for the settings Skills section (host/skills channel):
/// list per active workspace, toggle via setEnabled. Install/marketplace
/// flow is a later delta; entries the hub lists are already installed.
final skillsListProvider = FutureProvider<List<SkillItem>?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  if (rpc == null || ws == null) return null;
  final res = await rpc('host/skills/list', {'workspacePath': ws.path});
  final m = res is Map ? res : const {};
  final rows = m['skills'] is List ? m['skills'] as List : const [];
  return [
    for (final e in rows)
      if (e is Map)
        SkillItem(
          id: '${e['id'] ?? ''}',
          name: '${e['name'] ?? e['id'] ?? ''}',
          description: '${e['description'] ?? ''}'.isEmpty
              ? null
              : '${e['description'] ?? ''}',
          scope: switch ('${e['scope'] ?? 'user'}') {
            'workspace' => 'workspace',
            'plugin' => 'plugin',
            _ => 'user',
          },
          enabled: e['enabled'] != false,
        ),
  ];
});

/// Toggle one skill; returns false on failure so the caller can reload.
Future<bool> setSkillEnabled(WidgetRef ref, SkillItem item, bool enabled) async {
  final rpc = ref.read(hostRpcProvider);
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  if (rpc == null || ws == null) return false;
  try {
    await rpc('host/skills/setEnabled', {
      'workspacePath': ws.path,
      'skillId': item.id ?? item.name,
      'enabled': enabled,
    });
    return true;
  } catch (_) {
    return false;
  }
}
