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
Future<String?> createProvider(HostRpc rpc, ProviderDraft d) async {
  try {
    final cfg = _config(d, const {});
    final r = await rpc('host/provider-settings/createPersonalProvider', {
      'args': [
        {'providerName': d.name, 'initialConfig': cfg},
      ],
    });
    final id = r is Map ? '${r['providerId'] ?? ''}' : '';
    if (id.isEmpty) return 'no provider id returned';
    // The API key goes through the overlay save too (create keeps the config
    // as given; the overlay is the documented key path).
    if (d.apiKey.isNotEmpty) {
      await rpc('host/provider-settings/savePersonalProviderOverlay', {
        'args': [
          id,
          cfg,
          {'providerName': d.name},
        ],
      });
    }
    if (d.modelId.isNotEmpty) {
      await rpc('host/provider-settings/addPersonalModel', {
        'args': [id, d.modelId, <String, dynamic>{}],
      });
    }
    return null;
  } catch (e) {
    return _err(e);
  }
}

/// Save edits. The overlay replaces the whole config and the view never
/// returns the key, so an unchanged key cannot be re-sent: when one is set
/// and the field is empty only name changes are saved.
Future<String?> saveProvider(HostRpc rpc, String id, ProviderDraft d) async {
  try {
    final v = await _view(rpc);
    final rows = v['providers'] is List ? v['providers'] as List : const [];
    final cur = rows.whereType<Map>().firstWhere(
      (p) => '${p['providerId']}' == id,
      orElse: () => const {},
    );
    final prev = cur['config'] is Map ? cur['config'] as Map : const {};
    final acc = prev['access'] is Map ? prev['access'] as Map : const {};
    final keySet = acc['apiKeySet'] == true;
    final api = prev['api'] is Map ? prev['api'] as Map : const {};
    final changed = '${api['baseUrl'] ?? ''}' != d.baseUrl ||
        '${api['type'] ?? ''}' != d.apiFormat;
    if (keySet && d.apiKey.isEmpty && changed) {
      return 'Re-enter the API key to change the endpoint.';
    }
    if (keySet && d.apiKey.isEmpty) {
      // Name only: keep the stored config untouched.
      await rpc('host/provider-settings/savePersonalProviderOverlay', {
        'args': [
          id,
          {...Map<String, dynamic>.from(prev)},
          {'providerName': d.name},
        ],
      });
      return null;
    }
    await rpc('host/provider-settings/savePersonalProviderOverlay', {
      'args': [
        id,
        _config(d, prev),
        {'providerName': d.name},
      ],
    });
    return null;
  } catch (e) {
    return _err(e);
  }
}

Future<String?> deleteProvider(HostRpc rpc, String id) async {
  try {
    await rpc('host/provider-settings/deletePersonalProvider', {'args': [id]});
    return null;
  } catch (e) {
    return _err(e);
  }
}

Future<String?> addModel(HostRpc rpc, String pid, String model) async {
  try {
    await rpc('host/provider-settings/addPersonalModel', {
      'args': [pid, model, <String, dynamic>{}],
    });
    return null;
  } catch (e) {
    return _err(e);
  }
}

Future<String?> deleteModel(HostRpc rpc, String pid, String model) async {
  try {
    await rpc('host/provider-settings/deletePersonalModel', {
      'args': [pid, model],
    });
    return null;
  } catch (e) {
    return _err(e);
  }
}

/// Display name for a model (empty clears it).
Future<String?> setModelLabel(
  HostRpc rpc,
  String pid,
  String model,
  String label,
) async {
  try {
    await rpc('host/provider-settings/setPersonalModelLabel', {
      'args': [pid, model, label],
    });
    return null;
  } catch (e) {
    return _err(e);
  }
}
