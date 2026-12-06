import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';

/// MCP server lifecycle (contract docs/mcp-lifecycle-contract.md, overlay
/// 84): statuses ride the agent method `mcp/list` as `host/mcp/list` (same
/// dispatch as the plugins/* agent methods), persistence rides the hub WS
/// channel `mcp-sync` (loadMcpFromUserDirectory / saveMcpToUserDirectory).
///
/// mcp/list {mode: connect|status} ->
///   {statuses: {name: {status, transport, toolCount, updatedAt, error?,
///   failureKind?}}}; failureKind in runtime_unavailable /
///   process_start_failed / connection_timeout / not_authenticated /
///   connection_failed. mode=connect waits up to ~8s and starts attempts;
///   mode=status reads the host cache.

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};

/// Candidates for the MCP import dialog (host/mcp-sync/
/// listLocalUserMcpCandidates): the servers another agent left on this machine.
///
/// The host answers every server it can see - the hub's own `zcode` file, the
/// cross-agent `agents` file, and `plugin` servers - so only `agents` is kept.
/// The other two are already this app's: importing them would either skip on
/// the name or duplicate a plugin's server under the same name.
Future<List<McpImportCandidate>> listMcpImportCandidates(HostRpc rpc) async {
  final res = await rpc('host/mcp-sync/listLocalUserMcpCandidates', const {});
  final rows = _asMap(res)['candidates'];
  final out = <McpImportCandidate>[];
  for (final r in rows is List ? rows : const []) {
    final k = McpImportCandidate.fromRow(r);
    if (k != null && k.source == 'agents') out.add(k);
  }
  return out;
}

/// Import the chosen servers (host/mcp-sync/importMcpServers): add the ones
/// missing by name to the hub's own config, skip the rest, and answer one row
/// per server with the host's own reason when one fails.
///
/// `localHomeDir` is the home the configs were read from. This app and the hub
/// share a machine, so passing the hub's own home makes the host's path rewrite
/// an identity: a server's args still point at the files they pointed at before.
Future<List<McpImportResult>> importMcpServers(
  HostRpc rpc,
  List<McpImportCandidate> chosen,
) async {
  final info = _asMap(await rpc('host/system/info', const {}));
  final res = await rpc('host/mcp-sync/importMcpServers', {
    'servers': [
      for (final k in chosen)
        {'name': k.name, 'config': k.config, 'enabled': k.enabled},
    ],
    'localHomeDir': '${info['homedir'] ?? '/'}',
  });
  final rows = _asMap(res)['results'];
  return [for (final r in rows is List ? rows : const []) ?McpImportResult.fromRow(r)];
}

/// Loads the persisted servers (mcp-sync) and merges live statuses
/// (mcp/list, reference merge rules in mcpStoreStatusList.ts) through the
/// shared mapping (reev_settings mcpServerItemFromHub): the section tests
/// drive the exact backend payload shapes through the same function.
Future<List<McpServerItem>> loadMcpServers(HostRpc rpc) async {
  final loaded = _asMap(await rpc('host/mcp-sync/loadMcpFromUserDirectory', const {}));
  final servers = [
    for (final s in loaded['servers'] is List ? loaded['servers'] as List : const [])
      _asMap(s),
  ];
  if (servers.isEmpty) return const [];

  final list = _asMap(await rpc('host/mcp/list', const {'mode': 'connect'}));
  final statuses = _asMap(list['statuses']);

  return [
    for (final s in servers)
      mcpServerItemFromHub(s, _asMap(statuses['${s['name'] ?? ''}'])),
  ];
}

/// Row switch: mcp-sync saveMcpToUserDirectory {action: set-enabled}.
Future<String?> toggleMcpServer(
    HostRpc? rpc, String name, bool enabled) async {
  if (rpc == null) return 'fault.service.unavailable';
  try {
    await rpc('host/mcp-sync/saveMcpToUserDirectory', {
      'action': 'set-enabled',
      'name': name,
      'enabled': enabled,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Form delete: mcp-sync saveMcpToUserDirectory {action: delete}.
Future<String?> deleteMcpServer(HostRpc? rpc, String name) async {
  if (rpc == null) return 'fault.service.unavailable';
  try {
    await rpc('host/mcp-sync/saveMcpToUserDirectory', {
      'action': 'delete',
      'name': name,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Persist one add/edit: mcp-sync saveMcpToUserDirectory {action: upsert}.
/// Returns an error text, or null on success.
Future<String?> saveMcpServer(
  HostRpc? rpc,
  String name,
  Map<String, Object?> config, {
  bool? enabled,
}) async {
  if (rpc == null) return 'fault.service.unavailable';
  try {
    await rpc('host/mcp-sync/saveMcpToUserDirectory', {
      'action': 'upsert',
      'name': name,
      'config': config,
      // The caller knows the server's enabled state at save time; say it
      // rather than rely on the callee's default (an upsert that drops the
      // flag silently re-enables a disabled server - auth surface).
      if (enabled != null) 'enabled': enabled,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Live MCP server list for Settings; null rpc (no hub) yields empty.
/// Refetch via ref.invalidate after writes.
final mcpServersProvider = FutureProvider<List<McpServerItem>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  return loadMcpServers(rpc);
});

/// Withheld MCP tools (host/mcp-pins/pending, contract pinned 2026-12-03):
/// [{server, tool, status new|changed, description}].
final mcpPendingPinsProvider =
    FutureProvider<List<McpPendingPinItem>>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const [];
  final res = await rpc('host/mcp-pins/pending', const {});
  final rows = res is List ? res : const [];
  return [
    for (final e in rows)
      if (e is Map) mcpPendingPinFromHub(e),
  ];
});

/// Approve withheld tools (host/mcp-pins/approveLive): writes the pins
/// from the manager's own tool infos and registers the released tools
/// into the live runtime registry. names == null approves the server's
/// whole pending set. Returns an error text or null.
Future<String?> approveMcpPins(
    WidgetRef ref, String server, List<String>? names) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  try {
    await rpc('host/mcp-pins/approveLive', {
      'server': server,
      if (names != null) 'names': names,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}
