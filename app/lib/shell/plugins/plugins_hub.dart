/// Hub wiring for the plugin/MCP-app pane: the real resource loader and
/// install runner over HostRpc (ext delta-30/32/35), plus the listener that
/// opens a pane when a tool result carries a UI payload.
library;

import 'dart:async';
import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

import '../host_services.dart';
import '../mention_hub.dart' show isHubBroadcastEvent;
import '../side_pane_tabs.dart';
import 'mcp_apps.dart';
import 'plugin_pane_host.dart';

/// scope id -> MCP server name (set when the pane is primed from a tool
/// result notification; the resource read needs it).
final pluginScopeServerProvider =
    StateProvider<Map<String, String>>((_) => const {});
final pluginScopeToolCallProvider =
    StateProvider<Map<String, String>>((_) => const {});

/// scope id -> builtin skill id. EMPTY for MCP-backed plugins (delta-36: do
/// NOT map serverName to skillId); only the marketplace/list flow sets this
/// for builtin bundle skills. MCP plugin tools have no needsInstall path.
final pluginScopeSkillProvider =
    StateProvider<Map<String, String>>((_) => const {});

Map<String, Object?> _asMap(Object? v) =>
    v is Map ? v.cast<String, Object?>() : const {};
List<Object?> _asList(Object? v) => v is List ? v : const [];

/// Real loader: host/mcp-apps/readResource {serverName, uri, workspacePath?}
/// -> {contents:[{uri, mimeType, text|blob, _meta?}], _meta?} (ext delta-35).
final realPluginResourceLoaderProvider =
    Provider<PluginResourceLoader>((ref) {
  return (scopeId, uri) async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) throw UnimplementedError('no hub transport');
    final server = ref.read(pluginScopeServerProvider)[scopeId];
    if (server == null) {
      throw StateError('no MCP server known for scope $scopeId');
    }
    final ws = ref.read(activeWorkspacePathProvider);
    Object? raw;
    try {
      raw = await rpc('host/mcp-apps/readResource', {
        'serverName': server,
        'uri': uri,
        if (ws != null) 'workspacePath': ws,
      });
    } catch (e) {
      // OAuth-gated server: pane owns the browser flow, hub owns exchange.
      final m = e.toString();
      if (m.contains('unauthorized') || m.contains('authorization')) {
        throw const PluginAuthRequired();
      }
      rethrow;
    }
    final res = _asMap(raw);
    Map<String, Object?>? htmlContent;
    for (final c in _asList(res['contents'])) {
      final m = _asMap(c);
      final mime = (m['mimeType'] as String? ?? '').split(';').first.trim();
      if (kMcpAppsHtmlMimeTypes.contains(mime)) {
        htmlContent = m;
        break;
      }
    }
    if (htmlContent == null) {
      throw StateError('no HTML content in $uri');
    }
    var text = htmlContent['text'] as String?;
    if (text == null && htmlContent['blob'] is String) {
      text = utf8.decode(base64.decode(htmlContent['blob'] as String),
          allowMalformed: true);
    }
    if (text == null) throw StateError('empty resource $uri');
    final meta = _asMap(htmlContent['_meta']).isNotEmpty
        ? _asMap(htmlContent['_meta'])
        : _asMap(res['_meta']);
    return PluginResource(html: text, meta: meta);
  };
});

const kMcpAppsHtmlMimeTypes = ['text/html', 'text/html;profile=mcp-app'];

/// Real install runner: host/skill-registry/installSkillDeps then poll
/// getSkill until installState == 'ready' (delta-32; no push events).
final realPluginInstallRunnerProvider =
    Provider<PluginInstallRunner>((ref) {
  return (scopeId) async* {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) throw UnimplementedError('no hub transport');
    final skillId = ref.read(pluginScopeSkillProvider)[scopeId];
    final ws = ref.read(activeWorkspacePathProvider);
    if (skillId == null || ws == null) {
      throw StateError('no skill mapping for scope $scopeId');
    }
    final res = _asMap(await rpc('host/skill-registry/installSkillDeps',
        {'workspacePath': ws, 'skillId': skillId}));
    if (res['installState'] == 'ready') return;
    if (res['started'] != true) {
      throw StateError('install did not start: ${res['installState']}');
    }
    yield null;
    final deadline = DateTime.now().add(const Duration(minutes: 10));
    while (DateTime.now().isBefore(deadline)) {
      await Future<void>.delayed(const Duration(seconds: 2));
      final g = _asMap(await rpc('host/skill-registry/getSkill',
          {'workspacePath': ws, 'skillId': skillId}));
      final st = _asMap(g['skill'])['installState'] ?? g['installState'];
      if (st == 'ready') return;
      if (st != 'installing') throw StateError('install failed: $st');
      yield null;
    }
    throw TimeoutException('install timed out');
  };
});

/// Real bridge sink: forwards a guest ui/* message to the server's MCP
/// transport (host/mcp-apps/uiMessage {serverName, toolCallId, message}).
/// Surface scopes have no toolCallId: the message is dropped (logged).
final realPluginBridgeSinkProvider =
    Provider<void Function(String scopeId, String message)>((ref) {
  return (scopeId, message) {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) return;
    final server = ref.read(pluginScopeServerProvider)[scopeId];
    final toolCallId = ref.read(pluginScopeToolCallProvider)[scopeId];
    if (server == null || toolCallId == null) return;
    unawaited(rpc('host/mcp-apps/uiMessage', {
      'serverName': server,
      'toolCallId': toolCallId,
      'message': message,
    }));
  };
});

/// Real OAuth (delta-36/38a): beginAuth returns the authorizationUrl; the
/// pane webview loads it and intercepts the loopback redirect, then
/// realPluginCompleteAuthProvider delivers the params via completeAuth.
final realPluginBeginAuthProvider = Provider<PluginBeginAuth>((ref) {
  return (scopeId) async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) throw UnimplementedError('no hub transport');
    final server = ref.read(pluginScopeServerProvider)[scopeId];
    if (server == null) throw StateError('no MCP server for scope $scopeId');
    final ws = ref.read(activeWorkspacePathProvider);
    final res = _asMap(await rpc('host/mcp-apps/beginAuth', {
      'serverName': server,
      'redirectUri': kMcpAppsRedirectUri,
      if (ws != null) 'workspacePath': ws,
    }));
    final url = res['authorizationUrl'];
    if (url is! String || url.isEmpty) {
      throw StateError('beginAuth returned no authorizationUrl');
    }
    return url;
  };
});

final realPluginAuthStatusProvider = Provider<PluginAuthStatus>((ref) {
  return (scopeId) async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) throw UnimplementedError('no hub transport');
    final server = ref.read(pluginScopeServerProvider)[scopeId];
    if (server == null) return false;
    final res = _asMap(
        await rpc('host/mcp-apps/authStatus', {'serverName': server}));
    return res['authorized'] == true;
  };
});

/// Real OAuth completion (delta-38a): completeAuth with the intercepted
/// redirect params, then poll authStatus until the exchange settles.
final realPluginCompleteAuthProvider = Provider<PluginCompleteAuth>((ref) {
  return (scopeId, params) async {
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) throw UnimplementedError('no hub transport');
    final server = ref.read(pluginScopeServerProvider)[scopeId];
    if (server == null) throw StateError('no MCP server for scope $scopeId');
    await rpc('host/mcp-apps/completeAuth', {
      'serverName': server,
      ...params,
    });
    final deadline = DateTime.now().add(const Duration(seconds: 30));
    while (DateTime.now().isBefore(deadline)) {
      final res = _asMap(
          await rpc('host/mcp-apps/authStatus', {'serverName': server}));
      if (res['authorized'] == true) return true;
      if (res['pending'] != true) return false;
      await Future<void>.delayed(const Duration(seconds: 1));
    }
    return false;
  };
});

/// Listens for mcp-apps/toolResult broadcasts and opens/primes the pane.
/// Wire once near the shell root: ref.watch(pluginToolResultListenerProvider).
final pluginToolResultListenerProvider = Provider<void>((ref) {
  StreamSubscription<Object?>? sub;
  try {
    final t = ref.watch(conversationTransportProvider);
    if (t is ReevWsConversationTransport) {
      sub = t.client.events.listen((e) {
        if (isHubBroadcastEvent(e, 'mcp-apps', 'uiMessage')) {
          // Host->guest notification: deliver into the mounted webview.
          final d = _asMap(_asMap(e.payload)['data']);
          final tc = d['toolCallId'];
          final msg = d['message'];
          if (tc is String && msg is String) {
            ref
                .read(pluginPaneProvider(pluginSandboxScopeIdTool(tc)).notifier)
                .deliverToGuest(msg);
          }
          return;
        }
        if (!isHubBroadcastEvent(e, 'mcp-apps', 'toolResult')) return;
        final n = _asMap(_asMap(e.payload)['data']);
        final ui = _asMap(n['ui']);
        final sessionId = n['sessionId'];
        final toolCallId = n['toolCallId'];
        final serverName = n['serverName'];
        final pluginId = ui['pluginId'];
        final resourceUri = ui['resourceUri'];
        if (sessionId is! String ||
            toolCallId is! String ||
            serverName is! String ||
            pluginId is! String ||
            resourceUri is! String ||
            ui['isError'] != null) {
          return;
        }
        final surface = readSurfaceId(ui['surface']);
        final scope = surface != null
            ? pluginSandboxScopeIdSurface(surface)
            : pluginSandboxScopeIdTool(toolCallId);
        final csp = McpWidgetCsp(
          connectDomains: _origins(ui, 'connectDomains'),
          resourceDomains: _origins(ui, 'resourceDomains'),
          frameDomains: _origins(ui, 'frameDomains'),
          baseUriDomains: _origins(ui, 'baseUriDomains'),
        );
        final mode = ui['preferredDisplayMode'];
        final descriptor = McpToolUiDescriptor(
          resourceUri: resourceUri,
          preferredDisplayMode:
              (mode == 'inline' || mode == 'fullscreen' || mode == 'pip')
                  ? mode as String
                  : null,
          csp: csp,
          prefersBorder: ui['prefersBorder'] is bool
              ? ui['prefersBorder'] as bool
              : null,
          surface: surface,
          showInline:
              ui['showInline'] is bool ? ui['showInline'] as bool : null,
        );
        ref.read(pluginScopeServerProvider.notifier).update(
            (m) => {...m, scope: serverName});
        ref.read(pluginScopeToolCallProvider.notifier).update(
            (m) => {...m, scope: toolCallId});
        unawaited(ref
            .read(pluginPaneProvider(scope).notifier)
            .load(
                descriptor: descriptor,
                title: pluginId,
                serverName: serverName,
                toolCallId: toolCallId));
        ref.read(paneTabsProvider.notifier).openPlugin(scope, pluginId);
      });
    }
  } on UnimplementedError {
    // Tests/fixtures without a WS transport.
  }
  ref.onDispose(() => sub?.cancel());
});

List<String> _origins(Map<String, Object?> ui, String key) {
  final csp = _asMap(ui['csp']);
  final out = <String>[];
  for (final v in _asList(csp[key])) {
    final o = normalizeCspOrigin(v);
    if (o != null && !out.contains(o)) out.add(o);
  }
  return out;
}
