import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart'
    show ProviderDraft, ProviderModelMeta;
import 'package:reev_app/shell/provider_hub.dart';

void main() {
  Map<String, dynamic> view(String id) => {
        'revision': 2,
        'providers': [
          {
            'providerId': id,
            'providerName': 'NVIDIA',
            'config': {
              'api': {'type': 'openai-chat-completions', 'baseUrl': 'https://x'},
              'access': {'type': 'api-key', 'apiKeySet': true},
            },
            'models': [
              {'modelId': 'nemotron', 'config': {'displayName': 'Nemotron 3'}},
            ],
          },
        ],
      };

  test('saveProvider returns the mutation view for immediate commit', () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      if (m == 'host/provider-settings/getView') return view('nv');
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        return view('nv');
      }
      return null;
    }

    final (err, v) = await saveProvider(
        rpc, 'nv', const ProviderDraft(name: 'NVIDIA', baseUrl: 'https://x'));
    expect(err, isNull);
    expect(v, isNotNull);
    final items = providersFromView(v!);
    expect(items.single.name, 'NVIDIA');
    expect(items.single.models, ['nemotron']);
    expect(items.single.modelLabels['nemotron'], 'Nemotron 3');
  });

  test('createProvider keeps the last view-shaped response', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/createPersonalProvider') {
        return {'providerId': 'nv'};
      }
      if (m == 'host/provider-settings/addPersonalModel') return view('nv');
      return null;
    }

    final (err, v) = await createProvider(
        rpc,
        const ProviderDraft(
            name: 'NVIDIA',
            baseUrl: 'https://x',
            apiKey: 'k',
            modelId: 'nemotron'));
    expect(err, isNull);
    expect(v, isNotNull);
  });

  test('mutations without a view in the response still succeed', () async {
    Future<Object?> rpc(String m, Map<String, dynamic> p) async => null;
    final (err, v) = await deleteProvider(rpc, 'nv');
    expect(err, isNull);
    expect(v, isNull);
  });

  test('removeProviderKey sends an explicit empty apiKey to clear', () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/getView') return view('nv');
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        sent = p;
        return view('nv');
      }
      return null;
    }

    final (err, v) = await removeProviderKey(
        rpc, 'nv', const ProviderDraft(name: 'NVIDIA', baseUrl: 'https://x'));
    expect(err, isNull);
    expect(v, isNotNull);
    final args = sent!['args'] as List;
    final cfg = args[1] as Map;
    final access = cfg['access'] as Map;
    // The host keeps a key when apiKey is absent; '' is the clear signal.
    expect(access['type'], 'api-key');
    expect(access.containsKey('apiKey'), isTrue);
    expect(access['apiKey'], '');
    expect(access.containsKey('apiKeySet'), isFalse);
    // The rest of the connection survives the clear.
    expect((cfg['api'] as Map)['baseUrl'], 'https://x');
    expect((cfg['api'] as Map)['type'], 'openai-chat-completions');
  });

  // --- Overlay audit (host REPLACES the config object) ----------------------
  //
  // savePersonalProviderOverlay replaces the stored config, so every caller
  // must send the complete object it wants stored. These tests pin that for
  // each path that can reach the overlay, and pin that the remaining mutation
  // paths never touch it.

  Map<String, dynamic> richView() => {
        'revision': 3,
        'providers': [
          {
            'providerId': 'nv',
            'providerName': 'NVIDIA',
            'config': {
              'api': {'type': 'openai-chat-completions', 'baseUrl': 'https://x'},
              'access': {'type': 'api-key', 'apiKeySet': true},
              'enabled': true,
              'headers': {'x-tenant': 'acme'},
              'customFutureField': 42,
            },
            'models': [
              {'modelId': 'nemotron', 'config': {'displayName': 'Nemotron 3'}},
            ],
          },
        ],
      };

  test('saveProvider sends the complete stored config, not just the draft',
      () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/getView') return richView();
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        sent = p;
        return richView();
      }
      return null;
    }

    final (err, _) = await saveProvider(
        rpc,
        'nv',
        const ProviderDraft(
            name: 'NVIDIA', baseUrl: 'https://y', apiFormat: 'anthropic-messages'));
    expect(err, isNull);
    final cfg = (sent!['args'] as List)[1] as Map;
    expect((cfg['api'] as Map)['baseUrl'], 'https://y'); // edited field
    expect((cfg['api'] as Map)['type'], 'anthropic-messages');
    // Fields the draft does not own survive the replace.
    expect(cfg['enabled'], true);
    expect(cfg['headers'], {'x-tenant': 'acme'});
    expect(cfg['customFutureField'], 42);
    // The key is untouched: absent, so the host keeps what it has.
    expect((cfg['access'] as Map).containsKey('apiKey'), isFalse);
    expect((cfg['access'] as Map)['type'], 'api-key');
    expect(cfg.containsKey('apiKeySet'), isFalse);
  });

  test('removeProviderKey sends the complete config plus the clear signal',
      () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/getView') return richView();
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        sent = p;
        return richView();
      }
      return null;
    }

    final (err, _) = await removeProviderKey(
        rpc, 'nv', const ProviderDraft(name: 'NVIDIA', baseUrl: 'https://x'));
    expect(err, isNull);
    final cfg = (sent!['args'] as List)[1] as Map;
    expect((cfg['access'] as Map)['apiKey'], '');
    expect((cfg['access'] as Map)['type'], 'api-key');
    expect(cfg['enabled'], true);
    expect(cfg['headers'], {'x-tenant': 'acme'});
    expect(cfg['customFutureField'], 42);
  });

  test('createProvider overlay carries the initial config and the new key',
      () async {
    Map<String, dynamic>? overlay;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/createPersonalProvider') {
        return {'providerId': 'nv'};
      }
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        overlay = p;
        return richView();
      }
      return null;
    }

    final (err, _) = await createProvider(
        rpc,
        const ProviderDraft(
            name: 'NVIDIA', baseUrl: 'https://x', apiKey: 'k-123'));
    expect(err, isNull);
    final cfg = (overlay!['args'] as List)[1] as Map;
    expect((cfg['api'] as Map)['baseUrl'], 'https://x');
    expect((cfg['access'] as Map)['apiKey'], 'k-123');
    expect((overlay!['args'] as List)[2], {'providerName': 'NVIDIA'});
  });

  test('an overlay path with no stored config refuses instead of truncating',
      () async {
    var overlays = 0;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/getView') {
        return {'providers': []}; // the provider is gone
      }
      if (m == 'host/provider-settings/savePersonalProviderOverlay') {
        overlays++;
        return null;
      }
      return null;
    }

    final (saveErr, saveView) = await saveProvider(
        rpc, 'nv', const ProviderDraft(name: 'NVIDIA', baseUrl: 'https://x'));
    final (keyErr, keyView) = await removeProviderKey(
        rpc, 'nv', const ProviderDraft(name: 'NVIDIA', baseUrl: 'https://x'));
    expect(saveErr, contains('no longer in the hub view'));
    expect(keyErr, contains('no longer in the hub view'));
    expect(saveView, isNull);
    expect(keyView, isNull);
    expect(overlays, 0);
  });

  test('model capabilities are declared in the patch and read back', () async {
    Map<String, dynamic>? sent;
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      if (m == 'host/provider-settings/setPersonalModelConfig') sent = p;
      return {
        'revision': 4,
        'providers': [
          {
            'providerId': 'nv',
            'providerName': 'NVIDIA',
            'config': {
              'api': {'type': 'openai-chat-completions', 'baseUrl': 'https://x'},
              'access': {'type': 'api-key', 'apiKeySet': true},
            },
            'models': [
              {
                'modelId': 'nemotron',
                'config': {
                  'displayName': 'Nemotron 3',
                  'properties': {
                    'supportsJsonSchemaOutput': true,
                    'supportsNativeWebSearch': false,
                    'supportsMidConversationSystem': true,
                  },
                },
              },
            ],
          },
        ],
      };
    }

    const meta = ProviderModelMeta(
      supportsJsonSchemaOutput: true,
      supportsMidConversationSystem: true,
    );
    final (err, view) = await setModelConfig(rpc, 'nv', 'nemotron', meta);
    expect(err, isNull);
    final patch = (sent!['args'] as List)[2] as Map;
    // Declared, not assumed: all three go out, and false is a value.
    expect(patch['supportsJsonSchemaOutput'], isTrue);
    expect(patch['supportsNativeWebSearch'], isFalse);
    expect(patch['supportsMidConversationSystem'], isTrue);

    // The same three come back off the view the hub returns.
    final item = providersFromView(view!).single;
    final read = item.modelMeta['nemotron']!;
    expect(read.supportsJsonSchemaOutput, isTrue);
    expect(read.supportsNativeWebSearch, isFalse);
    expect(read.supportsMidConversationSystem, isTrue);
  });

  test('every other mutation path uses its own RPC and never the overlay',
      () async {
    final calls = <String>[];
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls.add(m);
      return richView();
    }

    await setProviderEnabled(rpc, 'nv', false);
    await setModelEnabled(rpc, 'nv', 'nemotron', false);
    await reorderModels(rpc, 'nv', ['nemotron']);
    await setModelConfig(rpc, 'nv', 'nemotron', const ProviderModelMeta());
    await addModel(rpc, 'nv', 'extra');
    await deleteModel(rpc, 'nv', 'extra');
    await setModelLabel(rpc, 'nv', 'nemotron', 'Nemotron');
    await deleteProvider(rpc, 'nv');

    expect(calls, [
      'host/provider-settings/setPersonalProviderEnabled',
      'host/provider-settings/setPersonalModelEnabled',
      'host/provider-settings/reorderPersonalModels',
      'host/provider-settings/setPersonalModelConfig',
      'host/provider-settings/addPersonalModel',
      'host/provider-settings/deletePersonalModel',
      'host/provider-settings/setPersonalModelLabel',
      'host/provider-settings/deletePersonalProvider',
    ]);
    expect(calls.contains('host/provider-settings/savePersonalProviderOverlay'), isFalse);
  });

  // The card paints what the host sent and nothing else: the windows, their reset
  // times, and when the read was made. No reached flag travels from here - a window
  // with numbers spent is what the card reads.
  test('the account row carries the usage windows and the time they were read', () {
    final items = providersFromView({
      'revision': 1,
      'providers': [
        {
          'providerId': 'account:chatgpt-plan',
          'providerName': 'ChatGPT plan',
          'config': {
            'api': {
              'type': 'openai-responses',
              'baseUrl': 'https://chatgpt.com/backend-api/codex',
            },
            'access': {'type': 'chatgpt-account', 'entitled': true},
          },
          'models': [
            {'modelId': 'gpt-5-codex'},
          ],
          'account': {
            'signedIn': true,
            'email': 'a@b.c',
            'planUsageGranted': true,
            'usage': {
              'success': true,
              'plan': 'plus',
              'fetchedAt': 1765000000000,
              'quotas': {
                'session': {
                  'remainingPercent': 63.0,
                  'resetAt': '2027-01-15T08:00:00Z',
                },
              },
            },
          },
        },
      ],
    });
    final a = items.single.account!;
    expect(a.usageLoaded, isTrue);
    expect(a.plan, 'plus');
    expect(a.session!.remainingPercent, 63.0);
    expect(a.session!.resetAt, DateTime.parse('2027-01-15T08:00:00Z'));
    expect(a.fetchedAt, DateTime.fromMillisecondsSinceEpoch(1765000000000));
    expect(a.weekly, isNull, reason: 'a window the host did not send renders nothing');
  });

  // The payload a stale read leaves in the host cache, mapped end to end: this is
  // the body the normalizer prints for a spent session window whose reset has passed
  // (2023-11-14T22:13:20Z) plus its own fetchedAt. The provider-wide limit_reached
  // is true and does not reach the card; what travels is the numbers, their reset
  // times and when they were read.
  test('a stale spent read maps to numbers and a time, never to a reached flag', () {
    final items = providersFromView({
      'revision': 1,
      'providers': [
        {
          'providerId': 'account:chatgpt-plan',
          'access': {'type': 'chatgpt-account', 'accountType': 'chatgpt'},
          'account': {
            'signedIn': true,
            'email': 'a@b.c',
            'planUsageGranted': true,
            'usage': {
              'success': true,
              'plan': 'plus',
              'limitReached': true,
              'fetchedAt': 1700000060000,
              'resetCredits': {'availableCount': 1},
              'quotas': {
                'session': {
                  'usedPercent': 100.0,
                  'remainingPercent': 0.0,
                  'resetAt': '2023-11-14T22:13:20Z',
                },
                'weekly': {
                  'usedPercent': 55.0,
                  'remainingPercent': 45.0,
                  'resetAt': '2030-03-17T17:46:40Z',
                },
              },
            },
          },
        },
      ],
    });
    final a = items.single.account!;
    expect(a.usageLoaded, isTrue);
    expect(a.session!.remainingPercent, 0.0);
    expect(a.session!.resetAt, DateTime.parse('2023-11-14T22:13:20Z'));
    expect(a.weekly!.remainingPercent, 45.0);
    expect(a.fetchedAt, DateTime.fromMillisecondsSinceEpoch(1700000060000));
  });
}
