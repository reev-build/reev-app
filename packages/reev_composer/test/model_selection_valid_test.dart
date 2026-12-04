import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';

const _catalog = ModelCatalog(
  [ProviderOption('openai', 'ChatGPT')],
  [
    ModelOption('openai', 'gpt-5', 'gpt-5'),
    ModelOption('openai', 'gpt-5-mini', 'gpt-5-mini'),
  ],
);

/// d212: a pick the catalog no longer has must never reach the engine.
void main() {
  test('a live model passes through untouched', () {
    final sel = {'providerId': 'openai', 'modelId': 'gpt-5', 'thought': 1};
    expect(validModelSelection(sel, _catalog), sel);
  });

  test('a removed model is dropped', () {
    expect(
      validModelSelection(
          {'providerId': 'openai', 'modelId': 'gpt-5-codex'}, _catalog),
      isNull,
    );
  });

  test('a model from another provider is dropped', () {
    expect(
      validModelSelection(
          {'providerId': 'deepseek', 'modelId': 'gpt-5'}, _catalog),
      isNull,
    );
  });

  test('nothing saved stays nothing', () {
    expect(validModelSelection(null, _catalog), isNull);
    expect(validModelSelection(const {}, _catalog), isNull);
  });
}
