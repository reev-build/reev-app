import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

/// Run-9 device state: a live turn, the host composer in the slot with Stop,
/// then a permission request arrives mid-turn. The dock has to take the slot in
/// the same frame the composer leaves it, with real height on screen - the
/// device run reported the card in the accessibility tree while the composer
/// was still the thing on screen.
///
/// The rows here are one user turn, so no tool card is mounted anywhere in this
/// scene and there is nothing for a card assertion to point at. The surface
/// assertions are about the dock itself - its type, not only its key, so a key
/// re-pointed at another widget fails - which is the surface this file exists
/// to pin.
void main() {
  const rows = [
    UserInputRow('u1',
        text: 'Run three separate Bash tool calls, one at a time.'),
  ];

  SessionPaneState running(PermissionPrompt? permission) => SessionPaneState(
        title: 'Run three bash calls',
        modelLabel: 'GLM 4.6',
        contextUsage: 0.2,
        tasks: const [],
        rows: rows,
        capabilities: const SessionCapabilities(canStop: true),
        permission: permission,
      );

  const ask = PermissionPrompt('i1',
      subject: 'Bash',
      detail: 'echo one',
      options: [
        PermissionOption('a1', 'Allow once', kind: 'allowOnce'),
        PermissionOption('d', 'Deny', kind: 'deny'),
      ]);

  Widget host(SessionPaneController c) => MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c,
          composerBuilder: (ctx, slot) => Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Text('HOST-COMPOSER'),
              if (slot.state.capabilities.canStop) const Text('HOST-STOP'),
            ],
          ),
        ),
      );

  testWidgets('a mid-turn permission takes the composer slot in one pump',
      (t) async {
    t.view.physicalSize = const Size(411, 914);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);

    final c = FixtureController(running(null));
    await t.pumpWidget(host(c));
    expect(find.text('HOST-COMPOSER'), findsOneWidget);
    expect(find.text('HOST-STOP'), findsOneWidget);
    expect(find.byKey(const Key('permission-dock')), findsNothing);

    // The state delta lands exactly as the controller's notifier delivers it.
    (c.state as ValueNotifier<SessionPaneState>).value = running(ask);
    await t.pump();

    expect(find.text('HOST-COMPOSER'), findsNothing);
    expect(find.text('HOST-STOP'), findsNothing);
    final dock = find.byKey(const Key('permission-dock'));
    expect(dock, findsOneWidget);
    expect(find.byType(PermissionDock), findsOneWidget);
    expect(find.text('Allow once'), findsOneWidget);

    // Painted, not merely present: real height, inside the viewport.
    final r = t.getRect(dock);
    expect(r.height, greaterThan(0));
    expect(r.top, greaterThanOrEqualTo(0));
    expect(r.bottom, lessThanOrEqualTo(914));
    expect(t.takeException(), isNull);
  });

  testWidgets('answering gives the composer slot back in one pump', (t) async {
    t.view.physicalSize = const Size(411, 914);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);

    final c = FixtureController(running(ask));
    await t.pumpWidget(host(c));
    expect(find.byKey(const Key('permission-dock')), findsOneWidget);
    expect(find.byType(PermissionDock), findsOneWidget);

    (c.state as ValueNotifier<SessionPaneState>).value = running(null);
    await t.pump();

    expect(find.byKey(const Key('permission-dock')), findsNothing);
    expect(find.byType(PermissionDock), findsNothing);
    expect(find.text('HOST-COMPOSER'), findsOneWidget);
  });
}
