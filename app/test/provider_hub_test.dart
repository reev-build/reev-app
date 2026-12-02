import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart' show ProviderDraft;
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
}
