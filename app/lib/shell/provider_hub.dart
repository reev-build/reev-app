import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import 'model_registry_hub.dart';
import 'provider_auth.dart';

/// Sign out of the subscription account behind a provider row. Returns an
/// error text, or null on success.
Future<String?> signOutChatGptAccount(WidgetRef ref) async {
  try {
    await ref.read(chatGptAuthProvider.notifier).signOut();
    return null;
  } catch (e) {
    return '$e'.replaceFirst('Exception: ', '');
  }
}

/// Live model providers (hub `provider-settings` channel). Params are the
/// positional RPC args as `{args:[...]}`.
Future<Map<String, dynamic>> _view(HostRpc rpc) async {
  final r = await rpc('host/provider-settings/getView', {'args': []});
  return r is Map ? r.cast<String, dynamic>() : const {};
}

/// Model metadata from a view model row (`config`: enabled, properties
/// {contextWindow, inputFormat{supportsText..}}, optionSpecs
/// {maxOutputTokens{max}, reasoningLevel{values, map}}); the same shape the
/// reference reads in ProviderModelMetadata.ts.
/// Display name: config.properties.displayName (BE view); the older flat
/// config.displayName is still accepted.
String _displayName(Map m) {
  final c = m['config'] is Map ? m['config'] as Map : const {};
  final props = c['properties'] is Map ? c['properties'] as Map : const {};
  return '${props['displayName'] ?? c['displayName'] ?? ''}';
}

/// One nested model config (the reference's ModelConfigObject shape) as the
/// metadata the editor edits. Used for the stored config and for the
/// recommendation the host reports as `inheritedConfig`.
ProviderModelMeta _metaFromConfig(Map c) {
  final props = c['properties'] is Map ? c['properties'] as Map : const {};
  final spec = c['optionSpecs'] is Map ? c['optionSpecs'] as Map : const {};
  final fmt = props['inputFormat'] is Map ? props['inputFormat'] as Map : const {};
  final rl = spec['reasoningLevel'] is Map ? spec['reasoningLevel'] as Map : const {};
  final mo = spec['maxOutputTokens'] is Map ? spec['maxOutputTokens'] as Map : const {};
  return ProviderModelMeta(
    contextWindow: (props['contextWindow'] as num?)?.toInt(),
    maxOutputTokens: (mo['max'] as num?)?.toInt(),
    inputModalities: {
      if (fmt['supportsText'] != false) 'text',
      if (fmt['supportsImage'] == true) 'image',
      if (fmt['supportsVideo'] == true) 'video',
      if (fmt['supportsAudio'] == true) 'audio',
      if (fmt['supportsPdf'] == true) 'pdf',
    },
    reasoningLevels: [
      if (rl['values'] is List) for (final v in rl['values'] as List) '$v',
    ],
    reasoningMapping: rl['map'] is String ? rl['map'] as String : '',
    supportsJsonSchemaOutput: props['supportsJsonSchemaOutput'] == true,
    supportsNativeWebSearch: props['supportsNativeWebSearch'] == true,
    supportsMidConversationSystem: props['supportsMidConversationSystem'] == true,
  );
}

ProviderModelMeta _metaOf(Map m) {
  final c = m['config'] is Map ? m['config'] as Map : const {};
  final base = _metaFromConfig(c);
  final inh = m['inheritedConfig'];
  return ProviderModelMeta(
    contextWindow: base.contextWindow,
    maxOutputTokens: base.maxOutputTokens,
    // Top-level model.enabled is authoritative; config.enabled only if a rule set it.
    enabled: m['enabled'] != false && c['enabled'] != false,
    inputModalities: base.inputModalities,
    reasoningLevels: base.reasoningLevels,
    reasoningMapping: base.reasoningMapping,
    supportsJsonSchemaOutput: base.supportsJsonSchemaOutput,
    supportsNativeWebSearch: base.supportsNativeWebSearch,
    supportsMidConversationSystem: base.supportsMidConversationSystem,
    // Absent means the model follows the recommendation (reference:
    // `useRecommendedConfig !== false`); a hand-added model reports false.
    useRecommendedConfig: m['useRecommendedConfig'] != false,
    inherited: inh is Map ? _metaFromConfig(inh) : null,
  );
}

/// Recommended configuration for one model identity (`resolveModelConfig`). A
/// round trip: null when the host cannot answer, and the editor then shows no
/// switch rather than a value nobody read.
Future<ProviderModelResolution?> resolveModelConfig(
  HostRpc rpc,
  String providerId,
  String modelId,
) async {
  final r = await rpc('host/provider-settings/resolveModelConfig', {
    'args': [providerId, modelId],
  });
  if (r is! Map) return null;
  final inh = r['inheritedConfig'];
  return ProviderModelResolution(
    inherited: inh is Map ? _metaFromConfig(inh) : null,
    useRecommendedConfig: r['useRecommendedConfig'] != false,
  );
}

List<ProviderItem> providersFromView(Map<String, dynamic> v) {
  final rows = v['providers'] is List ? v['providers'] as List : const [];
  ProviderUsageWindow? window(Object? q) {
    if (q is! Map) return null;
    final p = q['remainingPercent'];
    if (p is! num) return null;
    final at = q['resetAt'];
    return ProviderUsageWindow(
      remainingPercent: p.toDouble().clamp(0, 100).toDouble(),
      resetAt: at is String ? DateTime.tryParse(at) : null,
    );
  }

  return [
    for (final e in rows)
      if (e is Map)
        () {
          final cfg = e['config'] is Map ? e['config'] as Map : const {};
          final api = cfg['api'] is Map ? cfg['api'] as Map : const {};
          final acc = cfg['access'] is Map ? cfg['access'] as Map : const {};
          final models = e['models'] is List ? e['models'] as List : const [];
          final keySet = acc['apiKeySet'] == true;
          final ids = [
            for (final m in models)
              if (m is Map) '${m['modelId']}',
          ];
          // Subscription account (ChatGPT plan): the host publishes the row
          // while signed in and carries the account block plus
          // access.entitled. No row means signed out.
          final a = e['account'] is Map ? e['account'] as Map : const {};
          final isAccount =
              e['account'] is Map || acc['type'] == 'chatgpt-account';
          final usage = a['usage'] is Map ? a['usage'] as Map : null;
          final quotas = usage != null && usage['quotas'] is Map
              ? usage['quotas'] as Map
              : const {};
          final entitled =
              acc['entitled'] == true || a['planUsageGranted'] == true;
          // Provider-level discovery outcome (`config.discovery`). Absent means
          // discovery has not run for this provider yet.
          final disc = cfg['discovery'] is Map ? cfg['discovery'] as Map : null;
          return ProviderItem(
            id: '${e['providerId']}',
            name: '${e['providerName'] ?? e['templateId'] ?? e['providerId']}',
            // An account row with no models needs attention: it is signed in
            // and entitled, so an empty model list is a fault, not a setup
            // step. The card carries the reason and the action.
            status: isAccount
                ? (ids.isEmpty
                      ? (entitled
                            ? ProviderStatus.error
                            : ProviderStatus.notConfigured)
                      : ProviderStatus.connected)
                : keySet
                ? ProviderStatus.connected
                : ProviderStatus.notConfigured,
            models: ids,
            baseUrl: '${api['baseUrl'] ?? ''}',
            apiFormat: '${api['type'] ?? 'openai-chat-completions'}',
            audioTranscription: api['audioTranscription'] == true,
            apiKeySet: keySet,
            enabled: e['enabled'] != false,
            account: isAccount
                ? ProviderAccount(
                    signedIn: a['signedIn'] == true,
                    email: '${a['email'] ?? ''}',
                    planUsageGranted: a['planUsageGranted'] is bool
                        ? a['planUsageGranted'] as bool
                        : null,
                    usageLoaded: usage != null && usage['success'] != false,
                    plan: usage != null &&
                            usage['plan'] is String &&
                            (usage['plan'] as String).isNotEmpty
                        ? usage['plan'] as String
                        : null,
                    fetchedAt: usage != null && usage['fetchedAt'] is num
                        ? DateTime.fromMillisecondsSinceEpoch(
                            (usage['fetchedAt'] as num).toInt(),
                          )
                        : null,
                    session: window(quotas['session']),
                    weekly: window(quotas['weekly']),
                  )
                : null,
            discovery: disc == null
                ? null
                : ProviderDiscovery(
                    failed: disc['state'] == 'failed',
                    code: '${disc['code'] ?? ''}',
                  ),
            modelMeta: {
              for (final m in models)
                if (m is Map) '${m['modelId']}': _metaOf(m),
            },
            // Display names live in the model rule config (`displayName`).
            modelLabels: {
              for (final m in models)
                if (m is Map && _displayName(m).isNotEmpty)
                  '${m['modelId']}': _displayName(m),
            },
          );
        }(),
  ];
}

final providersListProvider = FutureProvider<List<ProviderItem>?>((ref) async {
  // The hub view gains or loses the subscription-account row when the ChatGPT
  // sign-in changes, so the list follows that state instead of going stale.
  ref.watch(
    chatGptAuthProvider.select((s) => (s.signedIn, s.planUsageGranted)),
  );
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  return providersFromView(await _view(rpc));
});

/// Re-reads both catalog sources after a provider or model mutation.
///
/// The settings list ([providersListProvider]) and the composer's picker
/// ([registryModelCatalogProvider]) are separate providers over separate host
/// views. Invalidating only the first leaves the picker on the catalog it read
/// at start, so a model added by discovery shows on the settings screen and
/// nowhere else until the app restarts.
void refreshProviderCatalog(ProviderContainer container) {
  container.invalidate(providersListProvider);
  container.invalidate(registryModelCatalogProvider);
}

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
  // baseUrl goes as typed: the engine builds the Live WebSocket path itself.
  if (d.apiFormat == 'google-liveapi') {
    api['audioTranscription'] = d.audioTranscription;
  }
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
    // The create reply is {providerId, view}: the view is nested, so reading
    // it from the reply itself returned null and left the settings list
    // without the provider it had just created.
    var view = _asView(r) ?? (r is Map ? _asView(r['view']) : null);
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

/// Drop the stored API key. The host merges keys, so an ABSENT apiKey means
/// "keep" (see [_config]); an explicit empty string is the clear signal the
/// services layer honours (crates/reev-services/src/provider_config.rs,
/// merge_stored_api_key: empty string clears, view then reports
/// apiKeySet:false). `access.type` stays api-key: "none" is rejected by the
/// union discriminator.
Future<ProviderWrite> removeProviderKey(
  HostRpc rpc,
  String id,
  ProviderDraft d,
) async {
  try {
    final v = await _view(rpc);
    final rows = v['providers'] is List ? v['providers'] as List : const [];
    final cur = rows.whereType<Map>().firstWhere(
      (p) => '${p['providerId']}' == id,
      orElse: () => const {},
    );
    if (cur['config'] is! Map) {
      // The overlay REPLACES the stored config object, so writing without the
      // current one would drop every field this draft does not carry. Refuse
      // instead of sending a truncated config.
      return ('This provider is no longer in the hub view; reopen Settings.', null);
    }
    final prev = cur['config'] is Map ? cur['config'] as Map : const {};
    final cfg = _config(d, prev);
    final access = Map<String, dynamic>.from(
      cfg['access'] is Map ? cfg['access'] as Map : const {},
    )
      ..['type'] = 'api-key'
      ..['apiKey'] = '';
    cfg['access'] = access;
    final view = _asView(
        await rpc('host/provider-settings/savePersonalProviderOverlay', {
      'args': [
        id,
        cfg,
        {'providerName': d.name},
      ],
    }));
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
    if (cur['config'] is! Map) {
      // The overlay REPLACES the stored config object, so writing without the
      // current one would drop every field this draft does not carry. Refuse
      // instead of sending a truncated config.
      return ('This provider is no longer in the hub view; reopen Settings.', null);
    }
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

/// Model discovery (hub `provider-settings/discoverModels`): the hub reads the
/// saved base URL, API format and stored key and lists the provider's model
/// ids, so the key never leaves the hub. Throws with the hub's error text so
/// the Discover sheet can show why it is empty.
Future<List<DiscoveredModelItem>?> discoverModels(
  HostRpc rpc,
  String providerId, {
  ProviderDraft? draft,
}) async {
  // Optional draft = the card's unsaved baseUrl / apiFormat / apiKey, so
  // Discover works before Save (hub discoverModels second argument).
  final r = await rpc('host/provider-settings/discoverModels', {
    'args': [
      providerId,
      if (draft != null)
        {
          'baseUrl': draft.baseUrl,
          'apiFormat': draft.apiFormat,
          if (draft.apiKey.isNotEmpty) 'apiKey': draft.apiKey,
        },
    ],
  });
  if (r is! Map) throw Exception('unexpected discover response');
  if (r['success'] == false) {
    final e = r['error'];
    throw Exception(e is Map ? '${e['message'] ?? ''}' : '${e ?? ''}');
  }
  final rows = r['models'] is List ? r['models'] as List : const [];
  int? asInt(Object? v) => v is num ? v.toInt() : int.tryParse('${v ?? ''}');
  String labels(Object? v) => v is List ? v.join(', ') : '${v ?? ''}';
  // Canonical modality tokens for the editor; "document" is the providers'
  // spelling of pdf. Provider discovery is ours - no reference version has a
  // provider-model discovery dialog - so this mapping is ours, not a port.
  List<String> modalities(Object? v) => v is List
      ? [
          for (final m in v)
            if ('$m'.trim().isNotEmpty)
              '$m'.trim() == 'document' ? 'pdf' : '$m'.trim(),
        ]
      : const [];
  return [
    for (final m in rows)
      if (m is String && m.isNotEmpty)
        DiscoveredModelItem(id: m)
      else if (m is Map && '${m['id'] ?? m['modelId'] ?? ''}'.isNotEmpty)
        DiscoveredModelItem(
          id: '${m['id'] ?? m['modelId']}',
          contextWindow: asInt(m['contextWindow'] ?? m['context_length']),
          maxOutputTokens:
              asInt(m['maxOutputTokens'] ?? m['max_output_tokens']),
          inputModalities: modalities(m['input'] ?? m['inputModalities']),
          inputLabel: labels(m['input'] ?? m['inputModalities']),
          outputLabel: labels(m['output'] ?? m['outputModalities']),
        ),
  ];
}

/// Connectivity test (hub `provider-settings/testModelConnectivity`). Returns
/// null on success, else the error text (the page shows it with the identity).
Future<String?> testModelConnectivity(
  HostRpc rpc,
  String providerId,
  String modelId, {
  ProviderDraft? draft,
}) async {
  try {
    final r = await rpc('host/provider-settings/testModelConnectivity', {
      'args': [
        providerId,
        modelId,
        // Same shape as discoverModels' draft, so a typed, unsaved key and
        // base URL are tested as shown.
        if (draft != null)
          {
            'baseUrl': draft.baseUrl,
            'apiFormat': draft.apiFormat,
            if (draft.apiKey.isNotEmpty) 'apiKey': draft.apiKey,
          },
      ],
    });
    if (r is Map && r['success'] == true) return null;
    final e = r is Map ? r['error'] : null;
    final msg = e is Map ? '${e['message'] ?? ''}' : '${e ?? ''}';
    return msg.isEmpty ? 'test failed' : msg;
  } catch (e) {
    return _err(e);
  }
}

/// Persist the per-model enable switch (hub `setPersonalModelEnabled`).
Future<ProviderWrite> setModelEnabled(
  HostRpc rpc,
  String pid,
  String model,
  bool enabled,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/setPersonalModelEnabled', {
      'args': [pid, model, enabled],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Persist a drag reorder of one provider's models (hub `reorderPersonalModels`).
Future<ProviderWrite> reorderModels(
  HostRpc rpc,
  String pid,
  List<String> modelIds,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/reorderPersonalModels', {
      'args': [pid, modelIds],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Provider card switch (hub `setPersonalProviderEnabled`).
Future<ProviderWrite> setProviderEnabled(
  HostRpc rpc,
  String pid,
  bool enabled,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/setPersonalProviderEnabled', {
      'args': [pid, enabled],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Partial model-config write (hub `setPersonalModelConfig`): only the keys in
/// [patch] are sent, so everything the model inherits and the patch leaves out
/// is untouched. Used for a freshly added discovered model.
Future<ProviderWrite> patchModelConfig(
  HostRpc rpc,
  String pid,
  String model,
  Map<String, Object?> patch,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/setPersonalModelConfig', {
      'args': [pid, model, patch],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}

/// Persist one model's metadata (hub `setPersonalModelConfig`; a null patch
/// value deletes the key so cleared fields really clear).
Future<ProviderWrite> setModelConfig(
  HostRpc rpc,
  String pid,
  String model,
  ProviderModelMeta m,
) async {
  try {
    final view =
        _asView(await rpc('host/provider-settings/setPersonalModelConfig', {
      'args': [
        pid,
        model,
        {
          'contextWindow': m.contextWindow,
          'maxOutputTokens': m.maxOutputTokens,
          'inputModalities': m.inputModalities.toList()..sort(),
          'reasoningLevels': m.reasoningLevels.isEmpty ? null : m.reasoningLevels,
          'reasoningMapping':
              m.reasoningMapping.trim().isEmpty ? null : m.reasoningMapping,
          // All three are in the hub's MODEL_CONFIG_KEYS and land in
          // config.properties; false is a value, not an absence, because the
          // user is declaring what this model does.
          'supportsJsonSchemaOutput': m.supportsJsonSchemaOutput,
          'supportsNativeWebSearch': m.supportsNativeWebSearch,
          'supportsMidConversationSystem': m.supportsMidConversationSystem,
          // The switch travels with the full write: a model added with smart
          // configuration off has no other way to say so, and the hub treats
          // the key as part of a model rule's config (MODEL_CONFIG_KEYS).
          'useRecommendedConfig': m.useRecommendedConfig,
        },
      ],
    }));
    return (null, view);
  } catch (e) {
    return (_err(e), null);
  }
}
