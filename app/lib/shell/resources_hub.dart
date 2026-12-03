import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;

// Slash commands + hooks + workspace hook trust for the settings Commands
// and Hooks sections (host/commands, host/hooks channels, reev-extensions
// rpc.rs:540-712). Follows the skills_hub.dart shape: providers load,
// mutation helpers return an error text or null and the caller invalidates.

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

// ---------------------------------------------------------------- commands

/// host/commands/listAll {includeDisabled: true} -> {commands: [...]}.
/// BE-confirmed row shape (2026-12-03): filePath is the path key (skill
/// rows carry path internally; the merge maps them to filePath), prompt is
/// present on command-source rows only.
final commandsListProvider = FutureProvider<List<CommandItem>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  final res = _asMap(await rpc('host/commands/listAll', {
    if (ws != null) 'workspacePath': ws.path,
    'includeDisabled': true,
  }));
  final rows = res['commands'] is List ? res['commands'] as List : const [];
  return [for (final e in rows) if (e is Map) commandItemFromHub(e)];
});

/// Create (writeCommandFile) or update (updateCommandFile) one command
/// file. updateCommandFile fills missing prompt/description/argumentHint
/// from the existing file, so a config that carries every field the form
/// edits can never wipe the ones it doesn't.
Future<String?> saveCommand(
  WidgetRef ref,
  CommandItem? editing,
  CommandItem next,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'fault.service.unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc(
      editing == null
          ? 'host/commands/writeCommandFile'
          : 'host/commands/updateCommandFile',
      {
        if (ws != null) 'workspacePath': ws.path,
        'storageLevel': next.scopeIsWorkspace ? 'workspace' : 'user',
        if (editing != null && editing.filePath.isNotEmpty)
          'oldFilePath': editing.filePath,
        'config': {
          'name': next.name,
          'prompt': next.prompt,
          if (next.description != null) 'description': next.description,
          if (next.argumentHint.isNotEmpty)
            'argumentHint': next.argumentHint,
        },
      },
    );
    return null;
  } catch (e) {
    return '$e';
  }
}

Future<String?> deleteCommand(WidgetRef ref, CommandItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'fault.service.unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/commands/deleteCommandFile', {
      if (ws != null) 'workspacePath': ws.path,
      'filePath': item.filePath,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Row enable switch: host/commands/setCommandEnabled {filePath, enabled}.
Future<bool> setCommandEnabled(
  WidgetRef ref,
  CommandItem item,
  bool enabled,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/commands/setCommandEnabled', {
      if (ws != null) 'workspacePath': ws.path,
      'filePath': item.filePath,
      'enabled': enabled,
    });
    return true;
  } catch (_) {
    return false;
  }
}

// ---------------------------------------------------------------- hooks

/// host/hooks/loadHooks -> {hooks: [...], hooksEnabled: bool}. User scope
/// only: the hub reads ~/.claude/settings.json, so workspace hook rows do
/// not load here (reported as a hub gap; the trust flow below is the
/// workspace surface the hub does expose). Row keys are the BE-confirmed
/// hooks::from_legacy set (id, event, matcher?, type, command, url?,
/// headers?, prompt?, builtin?, params?, args?, async?, shell?,
/// statusMessage?, timeout?, enabled).
typedef HooksValue = ({List<HookItem> hooks, bool hooksEnabled});

final hooksListProvider = FutureProvider<HooksValue>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return (hooks: const <HookItem>[], hooksEnabled: true);
  final res = _asMap(await rpc('host/hooks/loadHooks', const {}));
  final rows = res['hooks'] is List ? res['hooks'] as List : const [];
  return (
    hooks: [for (final e in rows) if (e is Map) hookItemFromHub(e)],
    hooksEnabled: res['hooksEnabled'] != false,
  );
});

/// host/hooks/saveHooks {hooks: [...]}. hookItemToHub merges each edited
/// hook over the raw row it was loaded from, so keys the form does not
/// edit survive the round-trip. The backend preserves every other root key
/// of settings.json (it replaces only "hooks").
Future<String?> saveHooksList(WidgetRef ref, List<HookItem> hooks) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'fault.service.unavailable';
  try {
    await rpc('host/hooks/saveHooks', {
      'hooks': [for (final h in hooks) hookItemToHub(h)],
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

// ------------------------------------------------------- workspace trust

/// host/hooks/workspaceStatus {workspacePath} -> {hooks: [...], bundleDigest}.
/// BE-confirmed row shape (hook_trust::status, 2026-12-03):
/// hookDeclarationDigest + trustState (trusted | untrusted | storeInvalid);
/// storeInvalid means the trust store is invalid and nothing runs.
final hookTrustProvider = FutureProvider<List<HookTrustItem>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  if (ws == null) return const [];
  final res = _asMap(await rpc('host/hooks/workspaceStatus', {
    'workspacePath': ws.path,
  }));
  final rows = res['hooks'] is List ? res['hooks'] as List : const [];
  return [for (final e in rows) if (e is Map) hookTrustItemFromHub(e)];
});

Future<String?> grantHookTrust(WidgetRef ref, HookTrustItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'fault.service.unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  if (ws == null) return 'fault.service.unavailable';
  try {
    await rpc('host/hooks/trust', {
      'workspacePath': ws.path,
      'hookDeclarationDigest': item.digest,
      'grantedAt': DateTime.now().toUtc().toIso8601String(),
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

Future<String?> revokeHookTrust(WidgetRef ref, HookTrustItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'fault.service.unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  if (ws == null) return 'fault.service.unavailable';
  try {
    await rpc('host/hooks/revokeTrust', {
      'workspacePath': ws.path,
      'hookDeclarationDigest': item.digest,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}
