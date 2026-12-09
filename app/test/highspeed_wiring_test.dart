// Rows 28/29, the app's half: the session has to create the highspeed
// controller, because nothing in the app did and a surface with no controller
// cannot draw a card even when the host holds one.
//
// The second thing this pins is the label language. The surface's three labels
// carry English Dart stand-ins, so the moment a controller is supplied without
// the composer's labels the card would draw English inside an Arabic app. The
// session passes `composerLabels(context.r, ...)`, which maps all five highspeed
// labels to the generated catalog, so the Arabic below is the catalog's own text
// and the English stand-in must not be findable.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

/// The highspeed service, answered by the test: what the composer may draw is
/// decided by the controller's answers, so the answers are handed over directly.
class _Api implements HighspeedCardApi {
  _Api({this.card});

  HighspeedCard? card;
  bool drawing = false;

  @override
  Future<HighspeedSnapshot> snapshot() async =>
      HighspeedSnapshot(card: card, drawing: drawing);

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
  final expiresAt = DateTime.now().add(const Duration(minutes: 10));
  return HighspeedCard(
    cardId: 'card-1',
    taskId: 's1',
    provider: 'account:zai-highspeed-card',
    model: 'GLM-4.6-HS',
    issuedAt: expiresAt.subtract(const Duration(minutes: 5)),
    expiresAt: expiresAt,
  );
}

/// Mounts the real session screen with a composer identity, which is what makes
/// it draw a composer at all.
Future<SessionHarness> _mount(
  WidgetTester t, {
  required List<Override> overrides,
  Locale locale = const Locale('en'),
}) async {
  phoneWindow(t);
  final h = await mountSession(t, overrides: overrides, locale: locale);
  h.container.read(activeComposerBaseProvider.notifier).state = (
    workspace: const WorkspaceKey('/w'),
    scope: const ComposerScope('mobile', 'host', null),
  );
  await t.pump();
  await t.pump();
  return h;
}

void main() {
  testWidgets('a card the host holds reaches the composer, in Arabic',
      (t) async {
    await _mount(
      t,
      locale: const Locale('ar'),
      overrides: [
        highspeedCardApiProvider.overrideWithValue(_Api(card: _liveCard())),
      ],
    );

    const indicator = ValueKey('composer.highspeed.indicator');
    expect(find.byKey(indicator), findsOneWidget,
        reason: 'the session created a controller and load() adopted the card');
    expect(find.text('GLM-4.6-HS Highspeed'), findsOneWidget,
        reason: "the indicator draws the card's own model");

    // The catalog's word for the badge is "Highspeed" in both languages, so the
    // sentence that has to be Arabic is the tooltip's original-model line. It is
    // the one the surface would otherwise fill with its English stand-in.
    final ar = lookupReevL10n(const Locale('ar'));
    final en = lookupReevL10n(const Locale('en'));
    final tip = t.widget<Tooltip>(
        find.ancestor(of: find.byKey(indicator), matching: find.byType(Tooltip)));
    expect(tip.message, ar.chatHighspeedOriginalModel(''),
        reason: "the catalog's Arabic sentence, not the surface's stand-in");
    expect(ar.chatHighspeedOriginalModel(''),
        isNot(en.chatHighspeedOriginalModel('')),
        reason: 'the two catalogs have to differ for this assertion to mean anything');
  });

  testWidgets('the same card draws the English sentence in an English session',
      (t) async {
    await _mount(
      t,
      overrides: [
        highspeedCardApiProvider.overrideWithValue(_Api(card: _liveCard())),
      ],
    );

    const indicator = ValueKey('composer.highspeed.indicator');
    expect(find.byKey(indicator), findsOneWidget);
    final en = lookupReevL10n(const Locale('en'));
    final tip = t.widget<Tooltip>(
        find.ancestor(of: find.byKey(indicator), matching: find.byType(Tooltip)));
    expect(tip.message, en.chatHighspeedOriginalModel(''));
  });

  testWidgets('no highspeed service means no card and no crash', (t) async {
    await _mount(t, overrides: const []);

    expect(find.byType(HighspeedModelIndicator), findsNothing,
        reason: 'demo mode has no service, so there is nothing to draw');
    expect(t.takeException(), isNull);
  });
}
