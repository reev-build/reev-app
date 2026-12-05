import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/provider_hub.dart';
import 'package:reev_settings/reev_settings.dart';

Map<String, dynamic> _api(Object? params) {
  final cfg = ((params as Map)['args'] as List).firstWhere(
    (a) => a is Map && (a.containsKey('initialConfig') || a.containsKey('api')),
  ) as Map;
  final c = (cfg['initialConfig'] ?? cfg) as Map;
  return (c['api'] as Map).cast<String, dynamic>();
}

void main() {
  const live = ProviderDraft(
    name: 'Google Gemini Live',
    baseUrl: 'https://generativelanguage.googleapis.com',
    apiFormat: 'google-liveapi',
  );

  test('create sends google-liveapi, the base URL as typed, transcription off',
      () async {
    Object? sent;
    await createProvider((m, p) async {
      sent = p;
      return {'providerId': 'g1'};
    }, live);
    expect(_api(sent), {
      'type': 'google-liveapi',
      'baseUrl': 'https://generativelanguage.googleapis.com',
      'audioTranscription': false,
    });
  });

  test('save writes audioTranscription true for Live', () async {
    Object? sent;
    await saveProvider((m, p) async {
      // d228: save reads the stored row first (the overlay replaces the whole
      // config), so the view has to carry the provider being edited.
      if (m.endsWith('getView')) {
        return {
          'providers': [
            {
              'providerId': 'g1',
              'providerName': 'G',
              'config': {
                'api': {
                  'type': 'google-liveapi',
                  'baseUrl': 'https://generativelanguage.googleapis.com',
                  'audioTranscription': false,
                },
                'access': {'apiKeySet': true},
              },
              'models': [],
            },
          ],
        };
      }
      sent = p;
      return null;
    }, 'g1', const ProviderDraft(
      name: 'G',
      baseUrl: 'https://generativelanguage.googleapis.com',
      apiFormat: 'google-liveapi',
      audioTranscription: true,
    ));
    expect(_api(sent)['audioTranscription'], isTrue);
    expect(_api(sent)['baseUrl'], 'https://generativelanguage.googleapis.com');
  });

  test('other api types never get an audioTranscription key', () async {
    Object? sent;
    await createProvider((m, p) async {
      sent = p;
      return {'providerId': 'p'};
    }, const ProviderDraft(
      name: 'Chat',
      baseUrl: 'https://a.example/v1',
      audioTranscription: true,
    ));
    expect(_api(sent).containsKey('audioTranscription'), isFalse);
  });

  test('view read: audioTranscription and the live type round-trip', () {
    final items = providersFromView({
      'providers': [
        {
          'providerId': 'g1',
          'providerName': 'Gemini Live',
          'config': {
            'api': {
              'type': 'google-liveapi',
              'baseUrl': 'https://generativelanguage.googleapis.com',
              'audioTranscription': true,
            },
            'access': {'apiKeySet': true},
          },
          'models': [],
        },
        {
          'providerId': 'g2',
          'providerName': 'No flag',
          'config': {
            'api': {'type': 'google-liveapi', 'baseUrl': 'https://x'},
          },
          'models': [],
        },
      ],
    });
    expect(items[0].apiFormat, 'google-liveapi');
    expect(items[0].audioTranscription, isTrue);
    expect(items[1].audioTranscription, isFalse);
  });
}
