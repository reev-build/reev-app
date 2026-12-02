import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';

void main() {
  final settings = {
    'model': {
      'available': [
        {
          'ref': {'providerId': 'openai', 'modelId': 'gpt-x'},
          'label': 'GPT X',
          'providerLabel': 'OpenAI',
          'reasoning': {
            'levels': [
              {'value': 'low', 'label': 'Low'},
              {'value': 'high', 'label': 'High'},
            ],
            'defaultLevel': 'high',
          },
        },
        {
          'ref': {'providerId': 'zai', 'modelId': 'glm'},
          'label': 'GLM',
          'providerLabel': 'Z.ai',
        },
      ],
      'current': {'ref': {'providerId': 'openai', 'modelId': 'gpt-x'}},
    },
    'thoughtLevel': {'current': 'low'},
  };

  test('catalog is built from settings.model.available', () {
    final c = catalogFromSettings(settings)!;
    expect(c.providers.map((p) => p.label), ['OpenAI', 'Z.ai']);
    final m = c.modelsOf('openai').single;
    expect(m.thoughtLevels, ['Low', 'High']);
    expect(m.thoughtValues, ['low', 'high']);
    expect(m.defaultThought, 'high');
    expect(c.modelsOf('zai').single.thoughtLevels, isEmpty);
  });

  test('current selection maps the thought value to an index', () {
    final c = catalogFromSettings(settings)!;
    final s = currentSelectionFromSettings(settings, c)!;
    expect(s, {'providerId': 'openai', 'modelId': 'gpt-x', 'thought': 0});
  });

  test('empty or missing settings give an empty / null catalog', () {
    expect(catalogFromSettings(null), isNull);
    expect(catalogFromSettings({'model': {'available': []}})!.models, isEmpty);
  });
}
