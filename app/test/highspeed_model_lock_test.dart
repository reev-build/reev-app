// Rows 28/29: a card suppresses the model pill, so no model can be picked
// while one is active.
//
// This file used to be about the model-lock refusal line, which had no test
// because nothing could reach it. That line is gone from the catalog now
// (chatHighspeedModelLocked was deleted as unreachable, with no counterpart in
// the reference, which replaces the pill with the indicator instead of refusing
// a switch), so the refusal text is not named here at all. What is left is the
// behaviour that is real: the card replaces the pill, the host's model-menu
// handle cannot open a menu while the card is active, and nothing switches.
//
// The two reasons, both pinned below:
//
//   1. The composer registers the handle's `open` inside the pill branch
//      (view.dart:1383). While a card is active that branch is not built, so
//      the registered closure resolves `_modelMenuKey.currentState` against a
//      pill that is no longer in the tree and does nothing.
//   2. Even a menu opened before the card arrived cannot deliver a pick: the
//      card's arrival rebuilds the composer, the menu route closes and absorbs
//      pointers, and a tap on an item lands on RenderIgnorePointer. Measured:
//      the draft selection stays null.
//
// The second case is the control that makes the first mean something: with no
// card, the same handle registers and opens the menu, so the silence above is
// the card's doing and not the harness's.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

/// A highspeed service whose card can arrive mid-test, which is how a draw
/// answer lands while the composer is already on screen.
class _Api implements HighspeedCardApi {
  HighspeedCard? card;

  @override
  Future<HighspeedSnapshot> snapshot() async =>
      HighspeedSnapshot(card: card, drawing: false);

  @override
  Future<HighspeedPrepareResult> prepareTurn({
    required String taskId,
    required String providerId,
    required String model,
    String? reasoningLevel,
    int? waitBudgetMs,
    String? automationId,
  }) async => const HighspeedPrepareResult(kind: 'fallback');

  @override
  Future<bool> invalidateCard(String cardId) async => true;

  @override
  Future<HighspeedHealth?> healthy(String cardId) async => null;
}

HighspeedCard _liveCard() {
  final now = DateTime.now();
  return HighspeedCard(
    cardId: 'card-1',
    taskId: 's1',
    provider: 'account:zai-highspeed-card',
    model: 'GLM-4.6-HS',
    issuedAt: now,
    expiresAt: now.add(const Duration(minutes: 10)),
  );
}

const _catalog = ModelCatalog(
  [ProviderOption('zai', 'Z.ai')],
  [ModelOption('zai', 'glm', 'GLM-4.6'), ModelOption('zai', 'glm5', 'GLM-5')],
);

const _scope = ComposerScope('mobile', 'host', null);
const _key = ComposerKey(WorkspaceKey('/w'), _scope, 's1');
const _indicator = ValueKey('composer.highspeed.indicator');

/// Mounts the real session screen with a composer identity, which is what makes
/// it draw a composer at all, and with a controller the test can drive.
Future<SessionHarness> _mount(
  WidgetTester t,
  HighspeedCardController controller,
) async {
  phoneWindow(t);
  final h = await mountSession(t, overrides: [
    modelCatalogProvider.overrideWithValue(_catalog),
    highspeedCardControllerProvider('s1').overrideWithValue(controller),
  ]);
  h.container.read(activeComposerBaseProvider.notifier).state = (
    workspace: const WorkspaceKey('/w'),
    scope: _scope,
  );
  await t.pump();
  await t.pump();
  return h;
}

void main() {
  testWidgets('with a card active the model menu handle cannot reach a pick',
      (t) async {
    final api = _Api();
    final controller = HighspeedCardController(api: api);
    await controller.load();
    final h = await _mount(t, controller);

    // The card arrives the way a draw answer does: after the composer is up.
    api.card = _liveCard();
    await controller.load();
    await t.pump(const Duration(milliseconds: 20));
    await t.pump(const Duration(milliseconds: 20));
    expect(find.byKey(_indicator), findsOneWidget,
        reason: 'the card is drawn, so the pill is the branch that is missing');

    h.container.read(composerModelMenuProvider(_key)).open?.call();
    await t.pump(const Duration(milliseconds: 20));
    await t.pump(const Duration(milliseconds: 20));

    expect(find.text('GLM-5'), findsNothing,
        reason: 'no menu opened, so there was no pick to make');
    expect(
        h.container.read(composerDraftProvider(_scope)).modelSelection, isNull,
        reason: 'and nothing switched the model while the card was active');
  });

  testWidgets('with no card the same handle opens a menu', (t) async {
    final controller = HighspeedCardController(api: _Api());
    await controller.load();
    final h = await _mount(t, controller);

    final handle = h.container.read(composerModelMenuProvider(_key));
    expect(handle.open, isNotNull,
        reason: 'the pill registers the handle - this is the control');
    handle.open!.call();
    await t.pump(const Duration(milliseconds: 20));
    await t.pump(const Duration(milliseconds: 20));

    expect(find.text('GLM-5'), findsOneWidget,
        reason: 'the menu drew, so the silence in the case above is the card');
  });
}
