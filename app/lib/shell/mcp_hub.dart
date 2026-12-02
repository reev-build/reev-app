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

String _typeOf(Map<String, Object?> config) {
  final t = '${config['type'] ?? ''}';
  if (t == 'http' || t == 'sse') return t;
  return 'stdio';
}

McpStatus _statusOf(Map<String, Object?> snap, bool enabled) {
  if (snap.isEmpty) return enabled ? McpStatus.connecting : McpStatus.disabled;
  final failureKind = snap['failureKind'] as String?;
  switch ('${snap['status'] ?? ''}') {
    case 'connected':
      return McpStatus.connected;
    case 'connecting':
      return McpStatus.connecting;
    case 'failed':
      // OAuth-gated servers surface the authorization affordance.
      return failureKind == 'not_authenticated'
          ? McpStatus.needsAuth
          : McpStatus.failed;
    default: // disabled, disconnected, unknown
      return McpStatus.disabled;
  }
}

/// Loads the persisted servers (mcp-sync) and merges live statuses
/// (mcp/list, reference merge rules in mcpStoreStatusList.ts).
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
      () {
        final name = '${s['name'] ?? ''}';
        final config = _asMap(s['config']);
        final enabled = s['enabled'] != false;
        final snap = _asMap(statuses[name]);
        return McpServerItem(
          name: name,
          type: (snap['transport'] as String?) ?? _typeOf(config),
          status: _statusOf(snap, enabled),
          toolCount: (snap['toolCount'] as num?)?.toInt() ?? 0,
          error: snap['error'] as String?,
          failureKind: snap['failureKind'] as String?,
          command: '${config['command'] ?? ''}',
          args: config['args'] is List
              ? (config['args'] as List).join(' ')
              : '${config['args'] ?? ''}',
          url: '${config['url'] ?? ''}',
        );
      }(),
  ];
}

/// Persist one add/edit: mcp-sync saveMcpToUserDirectory {action: upsert}.
/// Returns an error text, or null on success.
Future<String?> saveMcpServer(
    HostRpc? rpc, String name, Map<String, Object?> config) async {
  if (rpc == null) return 'fault.service.unavailable';
  try {
    await rpc('host/mcp-sync/saveMcpToUserDirectory', {
      'action': 'upsert',
      'name': name,
      'config': config,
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
