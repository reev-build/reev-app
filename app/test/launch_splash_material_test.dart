import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Material;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/launch.dart';
import 'package:reev_design/testing.dart';

/// The splash paints before the app's own MaterialApp exists, so it has to
/// bring its own Material: without one, every line of text on the first frame
/// is drawn with Flutter's debug marker for text outside a Material (red,
/// double-underlined) in a debug build - which is the first thing anyone sees.
///
/// Its own file rather than a case in launch_splash_test.dart because that file
/// has patches queued against it; a new file cannot disturb their pre-images.
void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('the first frame paints its text inside a Material', (t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final never = Completer<LaunchReady>();

    await t.pumpWidget(ReevLaunch(
      boot: (onPhase, onLocale) => never.future,
      initialLocale: const Locale('ar'),
      readyBuilder: (_) => const SizedBox.shrink(),
    ));
    await t.pump(const Duration(milliseconds: 100));

    final wordmark = find.text('REEV');
    expect(wordmark, findsOneWidget, reason: 'the splash painted');
    expect(
      find.ancestor(of: wordmark, matching: find.byType(Material)),
      findsWidgets,
      reason: 'text outside a Material is drawn with the debug marker',
    );
  });
}
