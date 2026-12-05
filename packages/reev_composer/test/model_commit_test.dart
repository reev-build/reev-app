import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

const scope = ComposerScope('ns', 'host', 'p');

const catalog = ModelCatalog([
  ProviderOption('zai', 'Z.ai'),
], [
  ModelOption('zai', 'glm', 'GLM-4.6',
      thoughtLevels: ['Off', 'Low', 'Medium', 'High']),
]);

void main() {
  final glm = catalog.modelsOf('zai').first;
  late FakeTransport transport;
  late ProviderContainer c;

  setUp(() {
    transport = FakeTransport();
    final overrides = [
      conversationTransportProvider.overrideWithValue(transport)
    ];
    c = ProviderContainer(overrides: overrides);
  });

  tearDown(() => c.dispose());

  ComposerDraftNotifier draft() =>
      c.read(composerDraftProvider(scope).notifier);
  Map<String, dynamic>? selection() =>
      c.read(composerDraftProvider(scope)).modelSelection;

  test('a rejected level goes back to the selection the draft held', () {
    draft().update((d) => d.copyWith(
        modelSelection: {'providerId': 'zai', 'modelId': 'glm', 'thought': 1}));
    final before = selection();
    draft().selectThought(ToolbarSelection('zai', 'glm', 1), 3);
    expect(selection()!['thought'], 3);
    draft().revertToSession(catalog, before);
    expect(selection(), {'providerId': 'zai', 'modelId': 'glm', 'thought': 1});
  });

  test('with nothing selected before the tap the level clears, it does not jump to the top',
      () {
    draft().selectThought(ToolbarSelection('zai', 'glm', null), 2);
    draft().revertToSession(catalog, null);
    expect(selection(), {'providerId': 'zai', 'modelId': 'glm'});
  });

  testWidgets('the commit sends the revision it was handed and reports the ack',
      (tester) async {
    late WidgetRef ref;
    await tester.pumpWidget(ProviderScope(
      overrides: [conversationTransportProvider.overrideWithValue(transport)],
      child: Consumer(builder: (context, r, _) {
        ref = r;
        return const SizedBox.shrink();
      }),
    ));
    final admitted = await commitModelConfig(ref, 's1', glm,
        thoughtIndex: 2, baseRevision: 7);
    expect(admitted.outcome, CommitOutcome.committed);
    expect(transport.commands, ['switchModelConfig']);
    expect(transport.lastBaseRevision, 7);

    // A refused ack is a rejection: only then does the pill go back.
    transport.commandAcks.add(CommandAckResult('cmd-1', 'rejected', 7));
    final refused = await commitModelConfig(ref, 's1', glm,
        thoughtIndex: 2, baseRevision: 7);
    expect(refused.outcome, CommitOutcome.rejected);

    // No revision yet: nothing is sent, and that is not a rejection.
    transport.commands.clear();
    final noRevision = await commitModelConfig(ref, 's1', glm, thoughtIndex: 2);
    expect(noRevision.outcome, CommitOutcome.unavailable);
    expect(transport.commands, isEmpty);
  });

  testWidgets('a stale ack is not a refusal: the pick is re-sent at the decided revision',
      (tester) async {
    late WidgetRef ref;
    await tester.pumpWidget(ProviderScope(
      overrides: [conversationTransportProvider.overrideWithValue(transport)],
      child: Consumer(builder: (context, r, _) {
        ref = r;
        return const SizedBox.shrink();
      }),
    ));
    // The engine admits switchModelConfig only on an exact revision match and
    // the revision moves on every streaming frame, so a session that has seen
    // activity answers 'stale' to a good switch. Re-sending at the revision
    // the host decided at is what keeps the user's tap.
    transport.commandAcks.add(CommandAckResult('cmd-1', 'stale', 12));
    final committed = await commitModelConfig(ref, 's1', glm,
        thoughtIndex: 2, baseRevision: 7);
    expect(committed.outcome, CommitOutcome.committed);
    expect(transport.commands, ['switchModelConfig', 'switchModelConfig']);
    expect(transport.lastBaseRevision, 12);

    // A second stale is still not a refusal: the pick stays, nothing reverts.
    transport.commands.clear();
    transport.commandAcks.addAll([
      CommandAckResult('cmd-1', 'stale', 12),
      CommandAckResult('cmd-2', 'stale', 13),
    ]);
    final twice =
        await commitModelConfig(ref, 's1', glm, thoughtIndex: 2, baseRevision: 7);
    expect(twice.outcome, CommitOutcome.unavailable);
    expect(transport.commands, ['switchModelConfig', 'switchModelConfig']);

    // A real refusal after the retry still puts the pill back.
    transport.commands.clear();
    transport.commandAcks.addAll([
      CommandAckResult('cmd-1', 'stale', 12),
      CommandAckResult('cmd-2', 'rejected', 13),
    ]);
    final refused =
        await commitModelConfig(ref, 's1', glm, thoughtIndex: 2, baseRevision: 7);
    expect(refused.outcome, CommitOutcome.rejected);
  });

  testWidgets('a refusal carries the host reason, and invents none when there is none',
      (tester) async {
    late WidgetRef ref;
    await tester.pumpWidget(ProviderScope(
      overrides: [conversationTransportProvider.overrideWithValue(transport)],
      child: Consumer(builder: (context, r, _) {
        ref = r;
        return const SizedBox.shrink();
      }),
    ));
    // The composer shows this, so it has to survive the trip from the ack.
    transport.commandAcks.add(CommandAckResult('cmd-1', 'rejected', 7,
        reasonCode: 'model.notInProvider',
        message: 'unknown model for provider'));
    final refused = await commitModelConfig(ref, 's1', glm,
        thoughtIndex: 2, baseRevision: 7);
    expect(refused.outcome, CommitOutcome.rejected);
    expect(refused.reasonCode, 'model.notInProvider');
    expect(refused.message, 'unknown model for provider');

    // A host that says nothing gets nothing invented.
    transport.commandAcks.add(CommandAckResult('cmd-2', 'rejected', 7));
    final bare = await commitModelConfig(ref, 's1', glm,
        thoughtIndex: 2, baseRevision: 7);
    expect(bare.outcome, CommitOutcome.rejected);
    expect(bare.reasonCode, isNull);
    expect(bare.message, isNull);
  });
}
