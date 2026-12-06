import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

import 'flow_test.dart' show Env;
import 'view_test.dart' show labels;

/// Reference rules for a model's thinking level, as the models surface lane
/// stated them:
///  a. levels come only from the model's own values, in order;
///  c. an explicit pick takes the highest level, a model switch clears the
///     previous one, and a restore never invents a level (an invalid level
///     clears to "no level" and the model stays);
///  e. a selection whose level is empty or not in the values is not submitted.
const _pillWs = WorkspaceKey('/w');
const _pillScope = ComposerScope('ns', 'host', 'p');
const _pillKey = ComposerKey(_pillWs, _pillScope, 's1');

ComposerLabels _pillLabels() => labels(false);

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

  testWidgets('no level chosen: the pill says Choose level, the send line says the whole thing',
      (t) async {
    final port = FakePort();
    final clock = FakeClock();
    final transport = FakeTransport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(transport),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(_catalog),
    ]);
    t.view.physicalSize = const Size(780, 1280);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposerView(composerKey: _pillKey, labels: _pillLabels()),
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    c.listen(conversationProvider('s1'), (_, _) {});
    c.listen(composerFlowProvider(_pillKey), (_, _) {});
    transport.onFrame?.call(
        'sub1', ConversationFrame.snapshot(snapshotWith(), toSeq: 1));
    await t.pump();
    clock.flushFrames();
    await t.pump();
    c.read(composerDraftProvider(_pillScope).notifier).update((d) => d.copyWith(
        text: 'Run the tests',
        modelSelection: {'providerId': 'a', 'modelId': 'm1'}));
    await t.pump();
    expect(find.text('Choose level'), findsOneWidget);
    await c.read(composerFlowProvider(_pillKey).notifier).submit();
    await t.pump();
    expect(find.text('Choose a thinking level'), findsOneWidget);
  });

  // The reference's collapse ladder (useComposerToolbarFit.ts): the effort
  // control gives up its word before a model name is cut, because the name is
  // what tells the user which model they are on. `_EffortCompact` in view.dart
  // measures the pair against the room the row has left on every layout pass.
  //
  // These two tests used to assert the opposite at 2.0x text - that the effort
  // chip was drawn whole - which was the behaviour before the ladder landed.
  // The ladder replaced that behaviour deliberately, so they now assert the
  // ladder: the word goes first, the level stays in the accessibility tree, and
  // the word comes back the moment the row has room for it.
  for (final rtl in const [false, true]) {
    testWidgets(
        '2x text: the effort chip gives up its word before the name is cut ${rtl ? 'ar' : 'en'}',
        (t) async {
      const longName = ModelCatalog([ProviderOption('a', 'A')], [
        ModelOption('a', 'm1', 'gpt-5-codex-with-a-very-long-model-name',
            thoughtValues: ['low', 'medium', 'high'],
            thoughtLevels: ['Low', 'Medium', 'High']),
      ]);
      final port = FakePort();
      final clock = FakeClock();
      final transport = FakeTransport();
      final c = ProviderContainer(overrides: [
        conversationTransportProvider.overrideWithValue(transport),
        composerPortProvider.overrideWithValue(port),
        clockProvider.overrideWithValue(clock),
        modelCatalogProvider.overrideWithValue(longName),
      ]);
      final semantics = t.ensureSemantics();
      t.view.physicalSize = const Size(780, 1280);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(UncontrolledProviderScope(
        container: c,
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          debugShowCheckedModeBanner: false,
          builder: (context, child) => MediaQuery(
            data: MediaQuery.of(context)
                .copyWith(textScaler: const TextScaler.linear(2)),
            child: Directionality(
                textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
                child: child!),
          ),
          home: Scaffold(
            body: Align(
              alignment: Alignment.bottomCenter,
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: ReevComposerView(
                    composerKey: _pillKey, labels: labels(rtl)),
              ),
            ),
          ),
        ),
      ));
      await t.pump();
      c.listen(conversationProvider('s1'), (_, _) {});
      c.listen(composerFlowProvider(_pillKey), (_, _) {});
      transport.onFrame?.call(
          'sub1', ConversationFrame.snapshot(snapshotWith(), toSeq: 1));
      await t.pump();
      clock.flushFrames();
      await t.pump();
      c.read(composerDraftProvider(_pillScope).notifier).update((d) => d.copyWith(
          modelSelection: {'providerId': 'a', 'modelId': 'm1'}));
      await t.pump();
      final word = labels(rtl).chooseLevel;
      // The ladder took the word: it is not drawn.
      expect(find.text(word), findsNothing);
      // The level is still read out, and the pill is still on screen.
      expect(find.bySemanticsLabel(RegExp(RegExp.escape(word))), findsOneWidget);
      // The name the ladder protected is still drawn, and nothing overflows.
      expect(
          find.bySemanticsLabel(
              RegExp(RegExp.escape('gpt-5-codex-with-a-very-long-model-name'))),
          findsOneWidget);
      expect(t.takeException(), isNull);
      semantics.dispose();
    });
  }

  testWidgets('1x text with a short name: the effort word is drawn whole',
      (t) async {
    final port = FakePort();
    final clock = FakeClock();
    final transport = FakeTransport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(transport),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(_catalog),
    ]);
    t.view.physicalSize = const Size(780, 1280);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: ReevComposerView(composerKey: _pillKey, labels: _pillLabels()),
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    c.listen(conversationProvider('s1'), (_, _) {});
    c.listen(composerFlowProvider(_pillKey), (_, _) {});
    transport.onFrame?.call(
        'sub1', ConversationFrame.snapshot(snapshotWith(), toSeq: 1));
    await t.pump();
    clock.flushFrames();
    await t.pump();
    c.read(composerDraftProvider(_pillScope).notifier).update((d) => d.copyWith(
        modelSelection: {'providerId': 'a', 'modelId': 'm1'}));
    await t.pump();
    // Room for the pair: the word is drawn, not a glyph.
    expect(find.text(labels(false).chooseLevel), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  group('wire', () {
    test('the level travels as its string value, never the index', () {
      final p = wireSwitchModelConfig(_catalog.models[0], 2);
      expect(p, {'provider': 'a', 'model': 'm1', 'thought': 'high'});
      expect(p['thought'], isA<String>());
    });

    test('a model with no levels omits thought entirely', () {
      expect(wireSwitchModelConfig(_catalog.models[2], null),
          {'provider': 'b', 'model': 'm3'});
    });

    test('a send carries options.reasoningLevel as a string', () {
      final w = wireModelSelection(
          {'providerId': 'a', 'modelId': 'm1', 'thought': 1}, _catalog)!;
      expect(w, {
        'providerId': 'a',
        'modelId': 'm1',
        'options': {'reasoningLevel': 'medium'},
      });
      expect((w['options'] as Map)['reasoningLevel'], isA<String>());
    });

    test('a send for a level-less model carries no options', () {
      final w = wireModelSelection({'providerId': 'b', 'modelId': 'm3'}, _catalog)!;
      expect(w, {'providerId': 'b', 'modelId': 'm3'});
      expect(w.containsKey('options'), isFalse);
    });

    test('the outgoing send request carries the string, not an int', () async {
      final e = Env(extra: [modelCatalogProvider.overrideWithValue(_catalog)]);
      await e.live();
      e.draftN.selectModel(_catalog, _catalog.models[0]);
      e.draftN.setText('hello');
      expect(await e.flow.submit(), SubmitResult.sent);
      final sent = e.port.sent.single.modelSelection!;
      expect(sent['options'], {'reasoningLevel': 'high'});
      expect(sent.toString().contains('thought: 2'), isFalse);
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
