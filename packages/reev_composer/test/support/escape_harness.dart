// Shared mount for the two Escape tests: a composer with a turn the user can
// stop, optionally wrapped in something that stands in for the pane.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

import '../fakes.dart';
import '../view_test.dart' show catalog, labels;

const ws = WorkspaceKey('/w');
const scope = ComposerScope('ns', 'host', 'p');

class EscapeHarness {
  EscapeHarness() {
    key = ComposerKey(ws, scope, 's1');
    c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(t),
      composerPortProvider.overrideWithValue(port),
      clockProvider.overrideWithValue(clock),
      modelCatalogProvider.overrideWithValue(catalog),
      mentionCatalogProvider.overrideWithValue(const MentionCatalog()),
    ]);
  }
  late final ComposerKey key;
  final t = FakeTransport();
  final port = FakePort();
  final clock = FakeClock();
  late final ProviderContainer c;

  /// [wrap] stands in for the pane: it receives the composer and returns what
  /// to mount, so a test can put a focusable sibling beside it or wrap it in a
  /// scope.
  Future<void> mount(WidgetTester tester,
      {Widget Function(Widget composer)? wrap}) async {
    tester.view.physicalSize = const Size(390 * 2, 700 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    final composer = ReevComposerView(
      composerKey: key,
      labels: labels(false),
      onAttach: () {},
    );
    await tester.pumpWidget(UncontrolledProviderScope(
      container: c,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: const [
          ...ReevL10n.localizationsDelegates,
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: wrap == null ? composer : wrap(composer),
            ),
          ),
        ),
      ),
    ));
    await tester.pump();
    await tester.pump();
    // A turn the user can stop: control.canStop is what flow.stop() reads.
    t.onFrame?.call(
        'sub1', ConversationFrame.snapshot(snapshotWith(canStop: true), toSeq: 1));
    await tester.pump();
    clock.flushFrames();
    await tester.pump();
  }
}
