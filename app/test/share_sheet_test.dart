import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/share_hub.dart';
import 'package:reev_app/shell/share_sheet.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_screens/reev_screens.dart';
import 'package:reev_state/reev_state.dart';

import 'support.dart';

/// The disclosure is the one thing standing between a user and a published
/// conversation, and it exists to be seen: the sheet has to show what is being
/// shared, Share has to be inert until the box is ticked, and a tap in that
/// state must not reach the hub at all. The hub contract is covered in
/// share_hub_test; this covers what a user actually touches.
class FakeRpc {
  final calls = <String>[];
  final params = <Map<String, dynamic>>[];
  /// Thrown by publish when set, so the failure line can be read.
  Object? publishError;
  /// What getCapabilities answers. The service's own values, narrowed.
  List<String> accessModes = ['private', 'public_readonly', 'public_importable'];
  /// Warnings the preflight answers with (files that will be skipped).
  List<Map<String, dynamic>> skippableWarnings = const [];
  /// Blocking issues the preflight answers with, in the hub's FailureIssue
  /// shape (code and scope are the only guaranteed fields).
  List<Map<String, dynamic>> blockingIssues = const [];
  Future<Object?> call(String method, Map<String, dynamic> p) async {
    calls.add(method);
    params.add(p);
    if (method.endsWith('publish') && publishError != null) throw publishError!;
    if (method.endsWith('getCapabilities')) {
      return {'publish': true, 'import': false, 'accessModes': accessModes};
    }
    if (method.endsWith('preflight')) {
      return {
        'revision': 1,
        'logEpoch': 1,
        'capabilitiesFingerprint': 'fp-1',
        'blockingIssues': blockingIssues,
        'skippableWarnings': skippableWarnings,
        'deferredIssues': [],
        'supportedArtifactTypes': ['markdown'],
        'turnResults': <Map<String, dynamic>>[],
      };
    }
    if (method.endsWith('publish')) return {'url': 'https://share/x', 'shareCode': 'ABC'};
    return null;
  }

  Iterable<String> get publishes => calls.where((m) => m.endsWith('/publish'));
}

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> mount(WidgetTester t, FakeRpc rpc) async {
    // Tall enough that the whole sheet fits without scrolling, so a tap on the
    // button is a tap on the button.
    t.view.physicalSize = const Size(390 * 3, 1400 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProviderScope(
      overrides: [
        conversationTransportProvider.overrideWithValue(FakeTransport()),
        hostRpcProvider.overrideWithValue(rpc.call),
      ],
      child: MaterialApp(
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        theme: ReevThemes.byIdTheme('zai-dark'),
        home: const Scaffold(
          body: ShareSheet(workspace: WorkspaceKey('/w'), sessionId: 's1'),
        ),
      ),
    ));
    // Preflight is a microtask plus a hub round trip; the preflighting phase
    // spins an indeterminate progress, so pumpAndSettle would never settle.
    for (var i = 0; i < 5; i++) {
      await t.pump(const Duration(milliseconds: 10));
    }
  }

  testWidgets('Share is inert until the disclosure is ticked', (t) async {
    final rpc = FakeRpc();
    await mount(t, rpc);

    final share = find.widgetWithText(ReevButton, 'Share');
    expect(share, findsOneWidget);
    expect(t.widget<ReevButton>(share).onPressed, isNull);

    // What the user sees: the button is dimmed, not merely inert.
    final dim = t.widgetList<Opacity>(
        find.ancestor(of: share, matching: find.byType(Opacity)));
    expect(dim.any((o) => o.opacity == 0.5), isTrue);

    // And a tap in that state never reaches the hub.
    await t.ensureVisible(share);
    await t.pump();
    await t.tap(share, warnIfMissed: false);
    await t.pump();
    expect(rpc.publishes, isEmpty);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    expect(t.widget<ReevButton>(find.widgetWithText(ReevButton, 'Share')).onPressed,
        isNotNull);

    await t.ensureVisible(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    await t.tap(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    expect(rpc.publishes, hasLength(1));
    final published = rpc.params[rpc.calls.indexOf(rpc.publishes.single)];
    expect(published['disclosureAcceptedAt'], isNotNull);
  });

  testWidgets('the title is the user\'s, not seeded from a preflight key',
      (t) async {
    final rpc = FakeRpc();
    await mount(t, rpc);

    // ConversationSharePreflightResult carries no title, so an untouched field
    // is empty and the hub receives an empty title rather than a pre-filled
    // one nobody typed.
    final field = find.byType(ReevTextField);
    expect(field, findsOneWidget);
    expect(t.widget<ReevTextField>(field).controller!.text, isEmpty);

    await t.enterText(field, 'Q3 numbers');
    await t.pump();
    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    await t.ensureVisible(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    await t.tap(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    expect(rpc.publishes, hasLength(1));
    final published = rpc.params[rpc.calls.indexOf(rpc.publishes.single)];
    expect(published['title'], 'Q3 numbers');
  });

  testWidgets('only the access modes the hub offered are selectable',
      (t) async {
    final rpc = FakeRpc()..accessModes = ['private', 'public_readonly'];
    await mount(t, rpc);

    // 'public_importable' was not offered, so it is not a radio the user can
    // pick and be refused for at publish.
    expect(find.text('Only me'), findsOneWidget);
    expect(find.text('Link: view only'), findsOneWidget);
    expect(find.text('Link: import & continue'), findsNothing);
    expect(find.byType(RadioListTile<String>), findsNWidgets(2));
  });

  testWidgets('publish sends the service mode string, not a label',
      (t) async {
    final rpc = FakeRpc();
    await mount(t, rpc);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    await t.ensureVisible(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    await t.tap(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    expect(rpc.publishes, hasLength(1));
    final published = rpc.params[rpc.calls.indexOf(rpc.publishes.single)];
    expect(published['accessMode'], 'private');

    // And a mode the hub offered is what a pick sends.
    expect(rpc.accessModes, contains(published['accessMode']));
  });

  testWidgets('no offered mode leaves Share inert even when ticked',
      (t) async {
    final rpc = FakeRpc()..accessModes = [];
    await mount(t, rpc);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    final share = find.widgetWithText(ReevButton, 'Share');
    expect(share, findsOneWidget);
    expect(t.widget<ReevButton>(share).onPressed, isNull);
    expect(rpc.publishes, isEmpty);
  });

  testWidgets('a blocking preflight issue stops the publish and says why',
      (t) async {
    final rpc = FakeRpc()
      ..blockingIssues = [
        {'code': 'invalid_selection', 'scope': 'conversation'},
      ];
    await mount(t, rpc);

    expect(find.text('Some content cannot be shared. Fix the issues below first.'),
        findsOneWidget);
    // invalid_selection has its own sentence, so the row is not the raw code.
    expect(find.text('The selected turns changed. Return to selection and choose them again.'),
        findsOneWidget);
    expect(find.textContaining('invalid_selection'), findsNothing);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    final share = find.widgetWithText(ReevButton, 'Share');
    expect(t.widget<ReevButton>(share).onPressed, isNull);
    await t.tap(share, warnIfMissed: false);
    await t.pump();
    expect(rpc.publishes, isEmpty);
  });

  testWidgets('a skipped file is named, and does not stop the publish',
      (t) async {
    final rpc = FakeRpc()
      ..skippableWarnings = [
        {
          'code': 'artifact_type_not_allowed',
          'scope': 'artifact',
          'turnOrdinal': 2,
          'artifactDisplayName': 'sheet.xlsx',
          'artifactType': 'xlsx',
          'allowedFormats': ['md', 'pdf'],
        },
      ];
    await mount(t, rpc);

    expect(find.text('Files will be skipped · Details'), findsOneWidget);
    // The app's sentence for that code, naming the turn and the file, and no
    // wire code on screen.
    expect(
        find.text(
            'Turn 2: sheet.xlsx (xlsx) is not supported and was skipped. Supported types: md, pdf.'),
        findsOneWidget);
    expect(find.textContaining('artifact_type_not_allowed'), findsNothing);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    await t.ensureVisible(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    await t.tap(find.widgetWithText(ReevButton, 'Share'));
    await t.pump();
    expect(rpc.publishes, hasLength(1));
  });

  testWidgets('a failed share shows a sentence, not the raw hub text', (t) async {
    final rpc = FakeRpc()
      ..publishError = Exception('reev.error.NOT_SIGNED_IN: no session');
    await mount(t, rpc);

    await t.ensureVisible(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.byType(ReevCheckbox));
    await t.pump();
    await t.tap(find.widgetWithText(ReevButton, 'Share'));
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(milliseconds: 10));
    }

    // The app's own sentence for that fault, and nothing that leaks the wire.
    final l = await ScreensL10n.delegate.load(const Locale('en'));
    expect(find.text(l.hubErrorNotSignedIn), findsOneWidget);
    expect(find.textContaining('reev.error'), findsNothing);
  });
}
