import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import 'services.dart';

/// Live skills for the settings Skills section: the skill registry
/// (host/skill-registry/listSkills) is the catalog of record - it carries
/// the 51-skill builtin bundle plus user/workspace skills. The legacy
/// host/skills/list service lists disk roots only and never sees the
/// bundle, which is why the page used to render its fixture placeholders.
/// The registry works without a workspace (it keys on the home dir), so
/// the list loads even before any conversation is open.
final skillsListProvider = FutureProvider<List<SkillItem>?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  final res = await rpc('host/skill-registry/listSkills', {
    if (ws != null) 'workspacePath': ws.path,
  });
  final m = res is Map ? res : const {};
  final rows = m['skills'] is List ? m['skills'] as List : const [];
  // Shared mapping (reev_settings): the page's bundle test drives the real
  // 51-skill index.json through this exact function.
  return skillItemsFromRegistryRows(rows);
});

/// Toggle one skill; returns false on failure so the caller can reload.
Future<bool> setSkillEnabled(WidgetRef ref, SkillItem item, bool enabled) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/skill-registry/setSkillEnabled', {
      if (ws != null) 'workspacePath': ws.path,
      'skillId': item.id ?? item.name,
      'enabled': enabled,
    });
    return true;
  } catch (_) {
    return false;
  }
}

/// Rescan skill roots and the bundle on the backend (reference: the
/// SkillsSection refresh action). The caller invalidates
/// [skillsListProvider] so the page reloads. Same rpc-first shape as
/// saveMcpServer: a null hub is the caller's problem.
Future<bool> refreshSkills(HostRpc rpc, String? workspacePath) async {
  try {
    await rpc('host/skill-registry/refresh', {
      if (workspacePath != null) 'workspacePath': workspacePath,
    });
    return true;
  } catch (_) {
    return false;
  }
}

/// Uninstall one skill (reference: the row delete action, hidden for
/// plugin-scope rows). Builtin bundle skills cannot be uninstalled; the
/// backend rejects them and the caller reloads the list.
Future<bool> uninstallSkill(
  HostRpc rpc,
  String? workspacePath,
  SkillItem item,
) async {
  try {
    await rpc('host/skill-registry/uninstallSkill', {
      if (workspacePath != null) 'workspacePath': workspacePath,
      'skillId': item.id ?? item.name,
    });
    return true;
  } catch (_) {
    return false;
  }
}
