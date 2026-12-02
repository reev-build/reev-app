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
  delta97RegistryMergeTests(settings);
}

void delta97RegistryMergeTests(Map<String, Object?> settings) {
  group('delta-97 registry merge', () {
    final registry = ModelCatalog(
      const [ProviderOption('openai', 'OpenAI'), ProviderOption('nvidia', 'NVIDIA')],
      const [
        ModelOption('openai', 'gpt-x', 'gpt-x'),
        ModelOption('nvidia', 'nemotron', 'Nemotron 3'),
      ],
    );

    test('mergeThoughtLevels fills levels only on provider+model match', () {
      final merged = mergeThoughtLevels(registry, settings);
      final x = merged.modelsOf('openai').single;
      expect(x.thoughtLevels, ['Low', 'High']);
      expect(x.thoughtValues, ['low', 'high']);
      expect(x.defaultThought, 'high');
      // Registry label is kept (settings only carry reasoning metadata).
      expect(x.label, 'gpt-x');
      // No settings entry for nvidia/nemotron: untouched.
      expect(merged.modelsOf('nvidia').single.thoughtLevels, isEmpty);
      // Nothing matched at all -> identical catalog instance.
      expect(mergeThoughtLevels(registry, null), same(registry));
    });

    test('catalogWithCurrent synthesizes a missing current model', () {
      final cur = {
        'model': {
          'current': {
            'ref': {'providerId': 'nvidia', 'modelId': 'nemotron-ultra'},
            'label': 'Nemotron Ultra',
          },
        },
      };
      final c = catalogWithCurrent(registry, cur);
      final m = c.modelsOf('nvidia').firstWhere((m) => m.id == 'nemotron-ultra');
      expect(m.label, 'Nemotron Ultra');
      expect(m.synthesized, isTrue);
      // Existing entries untouched; no duplicate when already present.
      expect(c.models.length, 3);
      expect(catalogWithCurrent(c, cur).models.length, 3);
    });

    test('catalogWithCurrent adds an unknown provider too', () {
      final cur = {
        'model': {
          'current': {
            'ref': {'providerId': 'acme', 'modelId': 'a1'},
          },
        },
      };
      final c = catalogWithCurrent(registry, cur);
      expect(c.providers.map((p) => p.id), contains('acme'));
      expect(c.modelsOf('acme').single.label, 'a1');
    });

    test('currentModelMissing ignores synthesized entries', () {
      final cur = {
        'model': {
          'current': {
            'ref': {'providerId': 'nvidia', 'modelId': 'gone'},
          },
        },
      };
      final c = catalogWithCurrent(registry, cur);
      // In the picker it shows, but for the "removed model" banner it is
      // still missing from the real catalog.
      expect(c.models.any((m) => m.id == 'gone'), isTrue);
      expect(currentModelMissing(cur, c), isTrue);
      final present = {
        'model': {
          'current': {
            'ref': {'providerId': 'nvidia', 'modelId': 'nemotron'},
          },
        },
      };
      expect(currentModelMissing(present, catalogWithCurrent(registry, present)), isFalse);
    });
  });
}
