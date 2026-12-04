import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';

import 'flow_test.dart' show Env;

/// Reference rules for a model's thinking level, as the models surface lane
/// stated them:
///  a. levels come only from the model's own values, in order;
///  c. an explicit pick takes the highest level, a model switch clears the
///     previous one, and a restore never invents a level (an invalid level
///     clears to "no level" and the model stays);
///  e. a selection whose level is empty or not in the values is not submitted.
const _catalog = ModelCatalog([
  ProviderOption('a', 'A'),
  ProviderOption('b', 'B'),
], [
  ModelOption('a', 'm1', 'M1', thoughtValues: ['low', 'medium', 'high'], thoughtLevels: ['Low', 'Medium', 'High']),
  ModelOption('a', 'm2', 'M2', thoughtValues: ['low', 'high'], thoughtLevels: ['Low', 'High']),
  ModelOption('b', 'm3', 'M3'),
  ModelOption('b', 'm4', 'M4', thoughtValues: ['on'], thoughtLevels: ['On']),
]);

void main() {
  group('resolveSelection', () {
    test('a fresh composer starts at the highest level', () {
      final s = resolveSelection(_catalog, null)!;
      expect((s.providerId, s.modelId, s.thoughtIndex), ('a', 'm1', 2));
    });

    test('a saved level the model still has is kept', () {
      final s = resolveSelection(
          _catalog, {'providerId': 'a', 'modelId': 'm1', 'thought': 1})!;
      expect((s.modelId, s.thoughtIndex), ('m1', 1));
    });

    test('a saved level the model no longer has clears to no level, model kept', () {
      final s = resolveSelection(
          _catalog, {'providerId': 'a', 'modelId': 'm2', 'thought': 3})!;
      expect((s.providerId, s.modelId, s.thoughtIndex), ('a', 'm2', null));
    });

    test('a saved selection with no level stays without one', () {
      final s = resolveSelection(_catalog, {'providerId': 'a', 'modelId': 'm1'})!;
      expect(s.thoughtIndex, isNull);
    });

    test('a model without levels has no level, fresh or restored', () {
      expect(resolveSelection(_catalog, {'providerId': 'b', 'modelId': 'm3'})!.thoughtIndex, isNull);
      expect(resolveSelection(const ModelCatalog([ProviderOption('b', 'B')], [ModelOption('b', 'm3', 'M3')]), null)!.thoughtIndex, isNull);
    });

    test('a single-level model takes that level when fresh, none when restored', () {
      expect(resolveSelection(_catalog, {'providerId': 'b', 'modelId': 'm4'})!.thoughtIndex, isNull);
      final fresh = ModelCatalog(const [ProviderOption('b', 'B')],
          [ModelOption('b', 'm4', 'M4', thoughtValues: ['on'], thoughtLevels: ['On'])]);
      final s = resolveSelection(fresh, null)!;
      expect((s.modelId, s.thoughtIndex), ('m4', 0));
    });
  });

  group('explicit pick', () {
    test('switching model clears the old level and takes the highest', () async {
      final e = Env();
      e.draftN.selectModel(_catalog, _catalog.models[0]);
      expect(e.draft.modelSelection!['thought'], 2);
      // m1 has three levels; picking m2 (two) must not carry index 2 across.
      e.draftN.selectModel(_catalog, _catalog.models[1]);
      expect(e.draft.modelSelection, {'providerId': 'a', 'modelId': 'm2', 'thought': 1});
    });

    test('switching to a model with no levels leaves no level behind', () async {
      final e = Env();
      e.draftN.selectModel(_catalog, _catalog.models[0]);
      e.draftN.selectModel(_catalog, _catalog.models[2]);
      expect(e.draft.modelSelection!.containsKey('thought'), isFalse);
    });
  });

  group('modelSelectionIssue', () {
    test('a level the model has submits', () {
      expect(modelSelectionIssue(_catalog, {'providerId': 'a', 'modelId': 'm1', 'thought': 1}), isNull);
    });

    test('a missing level on a model with levels does not submit', () {
      expect(modelSelectionIssue(_catalog, {'providerId': 'a', 'modelId': 'm1'}), 'noThought');
    });

    test('a level outside the values does not submit', () {
      expect(modelSelectionIssue(_catalog, {'providerId': 'a', 'modelId': 'm2', 'thought': 2}), 'noThought');
    });

    test('a model without levels submits without one', () {
      expect(modelSelectionIssue(_catalog, {'providerId': 'b', 'modelId': 'm3'}), isNull);
    });

    test('no selection at all is not this gate', () {
      expect(modelSelectionIssue(_catalog, null), isNull);
      expect(modelSelectionIssue(_catalog, {'providerId': 'zz', 'modelId': 'nope'}), isNull);
    });
  });

  test('submit refuses a levelled model with no level chosen', () async {
    final e = Env(extra: [modelCatalogProvider.overrideWithValue(_catalog)]);
    await e.live();
    e.draftN.selectModel(_catalog, _catalog.models[0]);
    // Force the "restored without a level" state the picker cannot produce.
    e.draftN.update((d) => d.copyWith(modelSelection: {'providerId': 'a', 'modelId': 'm1'}));
    e.draftN.setText('hello');
    expect(await e.flow.submit(), SubmitResult.notSent);
    expect(e.c.read(composerFlowProvider(e.key)).error, 'noThought');
    expect(e.port.sent, isEmpty);
  });
}
