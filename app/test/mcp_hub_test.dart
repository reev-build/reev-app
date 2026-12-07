import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/mcp_hub.dart';
import 'package:reev_settings/reev_settings.dart';

void main() {
  test('loadMcpServers merges mcp-sync records with mcp/list statuses',
      () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      if (m == 'host/mcp-sync/loadMcpFromUserDirectory') {
        return {
          'servers': [
            {
              'name': 'web',
              'config': {'type': 'http', 'url': 'https://x/mcp'},
              'enabled': true,
              'source': 'zcode',
            },
            {
              'name': 'mcp1',
              'config': {'command': 'npx', 'args': ['-y', 'srv']},
              'enabled': true,
              'source': 'zcode',
            },
            {
              'name': 'authd',
              'config': {'type': 'sse', 'url': 'https://x/sse'},
              'enabled': true,
              'source': 'zcode',
            },
            {
              'name': 'off',
              'config': {'command': 'srv'},
              'enabled': false,
              'source': 'agents',
            },
          ]
        };
      }
      if (m == 'host/mcp/list') {
        return {
          'statuses': {
            'web': {
              'status': 'connected',
              'transport': 'http',
              'toolCount': 7,
              'updatedAt': '2026-12-02T20:41:00.000Z',
            },
            'mcp1': {
              'status': 'failed',
              'transport': 'stdio',
              'toolCount': 0,
              'updatedAt': '2026-12-02T20:41:00.000Z',
              'error': 'runtime unavailable: npx is not installed',
              'failureKind': 'runtime_unavailable',
            },
            'authd': {
              'status': 'failed',
              'transport': 'sse',
              'toolCount': 0,
              'updatedAt': '2026-12-02T20:41:00.000Z',
              'error': 'authorization required',
              'failureKind': 'not_authenticated',
            },
          }
        };
      }
      return null;
    }

    final items = await loadMcpServers(rpc);
    expect(calls['host/mcp/list'], {'mode': 'connect'});
    expect(items, hasLength(4));

    final web = items.firstWhere((i) => i.name == 'web');
    expect(web.status, McpStatus.connected);
    expect(web.toolCount, 7);
    expect(web.type, 'http');
    expect(web.url, 'https://x/mcp');

    final mcp1 = items.firstWhere((i) => i.name == 'mcp1');
    expect(mcp1.status, McpStatus.failed);
    expect(mcp1.failureKind, 'runtime_unavailable');
    expect(mcp1.error, contains('npx'));
    expect(mcp1.type, 'stdio');
    expect(mcp1.command, 'npx');
    expect(mcp1.args, '-y srv');

    // OAuth-gated failure maps to the needsAuth row (authorization affordance).
    final authd = items.firstWhere((i) => i.name == 'authd');
    expect(authd.status, McpStatus.needsAuth);

    // No status record: a disabled server stays disabled.
    final off = items.firstWhere((i) => i.name == 'off');
    expect(off.status, McpStatus.disabled);
  });

  test('saveMcpServer upserts through mcp-sync', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return {'success': true};
    }

    final err = await saveMcpServer(rpc, 'mcp1', {
      'command': 'npx',
      'args': ['-y', 'srv'],
    });
    expect(err, isNull);
    expect(calls['host/mcp-sync/saveMcpToUserDirectory'], {
      'action': 'upsert',
      'name': 'mcp1',
      'config': {
        'command': 'npx',
        'args': ['-y', 'srv'],
      },
    });
  });

  test('saveMcpServer without a hub reports unavailable', () async {
    expect(await saveMcpServer(null, 'x', const {}), isNotNull);
  });

  test('editing a disabled server keeps it disabled (hub read-back)',
      () async {
    // Fake hub with the audited upsert semantics: it replaces the whole
    // entry with the incoming config and keeps enabled only when the call
    // passes it. The glue must say what it means.
    final store = <String, Map<String, dynamic>>{
      'off': {
        'name': 'off',
        'config': {'command': 'srv'},
        'enabled': false,
        'source': 'zcode',
      },
    };
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/mcp-sync/saveMcpToUserDirectory') {
        final name = p['name'] as String;
        if (p['action'] == 'upsert') {
          store[name] = {
            'name': name,
            'config': p['config'],
            'enabled': p.containsKey('enabled') ? p['enabled'] : true,
            'source': 'zcode',
          };
        } else if (p['action'] == 'set-enabled') {
          store[name]!['enabled'] = p['enabled'];
        }
        return {'success': true};
      }
      if (m == 'host/mcp-sync/loadMcpFromUserDirectory') {
        return {'servers': store.values.toList()};
      }
      throw UnsupportedError(m);
    }

    final err = await saveMcpServer(
      rpc,
      'off',
      {'command': 'srv', 'env': {'A': '1'}},
      enabled: false,
    );
    expect(err, isNull);
    // Read back from the hub, not from any local field.
    final loaded =
        await rpc('host/mcp-sync/loadMcpFromUserDirectory', const {}) as Map;
    final off =
        (loaded['servers'] as List).singleWhere((s) => s['name'] == 'off');
    expect(off['enabled'], isFalse);
    expect((off['config'] as Map)['env'], {'A': '1'});
  });

  test('toggleMcpServer posts the set-enabled action', () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      expect(m, 'host/mcp-sync/saveMcpToUserDirectory');
      sent = p;
      return {'success': true};
    }

    expect(await toggleMcpServer(rpc, 'web', false), isNull);
    expect(sent, {'action': 'set-enabled', 'name': 'web', 'enabled': false});
    expect(await toggleMcpServer(null, 'web', true), isNotNull);
  });

  test('deleteMcpServer posts the delete action', () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      expect(m, 'host/mcp-sync/saveMcpToUserDirectory');
      sent = p;
      return {'success': true};
    }

    expect(await deleteMcpServer(rpc, 'web'), isNull);
    expect(sent, {'action': 'delete', 'name': 'web'});
    expect(await deleteMcpServer(null, 'web'), isNotNull);
  });

  // Reference formToConfig (mcpSettingsShared.ts:90 @82a618d4): a stdio config carries
  // `type: "stdio"` like any other, and `env` is JSON text, not KEY=VALUE
  // lines - the form validates it with mcpJsonFieldValid and mcpFormFromConfig
  // preloads it as pretty JSON.
  test('mcpFormConfig builds stdio and remote configs', () {
    final stdio = mcpFormConfig(McpFormValue(
      name: 'mcp1',
      type: 'stdio',
      command: 'npx',
      args: '-y srv',
      env: '{"K": "V", "X": "Y"}',
    ));
    expect(stdio, {
      'type': 'stdio',
      'command': 'npx',
      'args': ['-y', 'srv'],
      'env': {'K': 'V', 'X': 'Y'},
    });
    final remote = mcpFormConfig(
        McpFormValue(name: 'web', type: 'http', url: 'https://x/mcp'));
    expect(remote, {'type': 'http', 'url': 'https://x/mcp'});
  });

  // Invalid env JSON is dropped rather than guessed at, matching the reference
  // ("ignore invalid json until save validation"). KEY=VALUE text is not env.
  test('mcpFormConfig drops env that is not JSON', () {
    final stdio = mcpFormConfig(McpFormValue(
      name: 'mcp1',
      type: 'stdio',
      command: 'npx',
      args: '',
      env: 'K=V',
    ));
    expect(stdio.containsKey('env'), isFalse);
    expect(stdio['args'], isEmpty);
  });
}
