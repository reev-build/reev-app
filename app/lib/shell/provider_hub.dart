import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';

/// Live model providers (hub `provider-settings` channel). Params are the
/// positional RPC args as `{args:[...]}`.
Future<Map<String, dynamic>> _view(HostRpc rpc) async {
  final r = await rpc('host/provider-settings/getView', {'args': []});
  return r is Map ? r.cast<String, dynamic>() : const {};
}

List<ProviderItem> providersFromView(Map<String, dynamic> v) {
  final rows = v['providers'] is List ? v['providers'] as List : const [];
  return [
    for (final e in rows)
      if (e is Map)
        () {
          final cfg = e['config'] is Map ? e['config'] as Map : const {};
          final api = cfg['api'] is Map ? cfg['api'] as Map : const {};
          final acc = cfg['access'] is Map ? cfg['access'] as Map : const {};
          final models = e['models'] is List ? e['models'] as List : const [];
          final keySet = acc['apiKeySet'] == true;
          return ProviderItem(
            id: '${e['providerId']}',
            name: '${e['providerName'] ?? e['templateId'] ?? e['providerId']}',
            status: keySet
                ? ProviderStatus.connected
                : ProviderStatus.notConfigured,
            models: [
              for (final m in models)
                if (m is Map) '${m['modelId']}',
            ],
            baseUrl: '${api['baseUrl'] ?? ''}',
            apiFormat: '${api['type'] ?? 'openai-chat-completions'}',
            apiKeySet: keySet,
            // Display names live in the model rule config (`displayName`).
            modelLabels: {
              for (final m in models)
                if (m is Map &&
                    m['config'] is Map &&
                    '${(m['config'] as Map)['displayName'] ?? ''}'.isNotEmpty)
                  '${m['modelId']}': '${(m['config'] as Map)['displayName']}',
            },
          );
        }(),
  ];
}

final providersListProvider = FutureProvider<List<ProviderItem>?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  return providersFromView(await _view(rpc));
});

String _err(Object e) => '$e'.replaceFirst('Exception: ', '');

/// A mutation response carrying the authoritative provider view (the hub
/// returns it so clients don't depend on its async persist; the original
/// commits this view directly instead of re-reading).
Map<String, dynamic>? _asView(Object? r) =>
    r is Map && r['providers'] is List ? r.cast<String, dynamic>() : null;

/// Mutation outcome: an error text, plus the authoritative view when the hub
/// returned one (committed by the caller immediately, re-fetch is backstop).
typedef ProviderWrite = (String? error, Map<String, dynamic>? view);

Map<String, dynamic> _config(ProviderDraft d, Map prev) {
  final api = Map<String, dynamic>.from(
    prev['api'] is Map ? prev['api'] as Map : const {},
  )..addAll({'type': d.apiFormat, 'baseUrl': d.baseUrl});
  final access = Map<String, dynamic>.from(
    prev['access'] is Map ? prev['access'] as Map : const {},
  )..remove('apiKeySet');
  if (d.apiKey.isNotEmpty) {
    access
      ..['type'] = 'api-key'
      ..['apiKey'] = d.apiKey;
  }
  return {
    ...Map<String, dynamic>.from(prev),
    'api': api,
    if (access.isNotEmpty) 'access': access,
  };
}

/// Create a custom provider and persist its API key. Returns an error text.
Future<ProviderWrite> createProvider(HostRpc rpc, ProviderDraft d) async {
  try {
    final cfg = _config(d, const {});
    final r = await rpc('host/provider-settings/createPersonalProvider', {
      'args': [
        {'providerName': d.name, 'initialConfig': cfg},
      ],
    });
    final id = r is Map ? '${r['providerId'] ?? ''}' : '';
    if (id.isEmpty) return ('no provider id returned', null);
    var view = _asView(r);
    // The API key goes through the overlay save too (create keeps the config
    // as given; the overlay is the documented key path).
    if (d.apiKey.isNotEmpty) {
      view = _asView(await rpc('host/provider-settings/savePersonalProviderOverlay', {
        'args': [
          id,
          cfg,
          {'providerName': d.name},
        ],
      })) ??
          view;
    }
    if (d.modelId.isNotEmpty) {
      view = _asView(await rpc('host/provider-settings/addPersonalModel', {
        'args': [id, d.modelId, <String, dynamic>{}],
      })) ??
          view;
    }
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Save edits. An empty key field keeps the stored key (hub merges).
Future<ProviderWrite> saveProvider(HostRpc rpc, String id, ProviderDraft d) async {
  try {
    final v = await _view(rpc);
    final rows = v['providers'] is List ? v['providers'] as List : const [];
    final cur = rows.whereType<Map>().firstWhere(
      (p) => '${p['providerId']}' == id,
      orElse: () => const {},
    );
    final prev = cur['config'] is Map ? cur['config'] as Map : const {};
    // The hub keeps the stored key when `apiKey` is absent.
    final view = _asView(
        await rpc('host/provider-settings/savePersonalProviderOverlay', {
      'args': [
        id,
        _config(d, prev),
        {'providerName': d.name},
      ],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

Future<ProviderWrite> deleteProvider(HostRpc rpc, String id) async {
  try {
    final view = _asView(await rpc(
        'host/provider-settings/deletePersonalProvider', {'args': [id]}));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

Future<ProviderWrite> addModel(HostRpc rpc, String pid, String model) async {
  try {
    final view = _asView(await rpc('host/provider-settings/addPersonalModel', {
      'args': [pid, model, <String, dynamic>{}],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

Future<ProviderWrite> deleteModel(HostRpc rpc, String pid, String model) async {
  try {
    final view = _asView(await rpc('host/provider-settings/deletePersonalModel', {
      'args': [pid, model],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Display name for a model (empty clears it).
Future<ProviderWrite> setModelLabel(
  HostRpc rpc,
  String pid,
  String model,
  String label,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/setPersonalModelLabel', {
      'args': [pid, model, label],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}
