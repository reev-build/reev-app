// A subscription that fails leaves the session screen showing the failure and
// a reconnect, not an empty conversation (reference
// SessionSubscriptionErrorPanel). Drives the real app: transport.subscribe
// throws, the repository goes to status error, the pane renders the panel.
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

const _failure = 'fault.websocket.connectionClosed: transport closed by host';

class _FailingTransport implements ConversationTransport {
  int subs = 0;
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subs++;
    throw TransportError(TransportErrorKind.other, _failure);
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class _Port implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(
          String id, String n, void Function(double) p) async =>
      'r';
}

void main() {
  setUpAll(loadReevTestFonts);

  for (final (tag, loc) in [('en', const Locale('en')), ('ar', const Locale('ar'))]) {
  testWidgets('a failed subscription shows the error and a reconnect ($tag)', (t) async {
    t.view.physicalSize = const Size(1080, 2400);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final kv = MemoryKvStore();
    final prefs = PrefsRepository(kv);
    final tr = _FailingTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        prefsRepositoryProvider.overrideWithValue(prefs),
        localeProvider.overrideWith((_) => loc),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(_Port()),
        modelCatalogProvider.overrideWithValue(const ModelCatalog(
            [ProviderOption('deepseek', 'DeepSeek')], [
          ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
              thoughtLevels: ['Off', 'On'],
              thoughtValues: ['off', 'on'],
              defaultThought: 'on')
        ])),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: RepaintBoundary(
          key: const Key('shot'),
          child: ReevApp(
              router: buildRouter(initialLocation: Routes.session('s1')))),
    ));
    for (var i = 0; i < 10; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(tr.subs, greaterThan(0), reason: 'the transport was asked');
    expect(find.byKey(const Key('subscription-error-panel')), findsOneWidget,
        reason: 'the pane shows the subscription failure');
    expect(find.textContaining('connectionClosed'), findsOneWidget,
        reason: 'the error text the transport reported');
    expect(find.byKey(const Key('subscription-error-reconnect')), findsOneWidget,
        reason: 'a way back');
    await t.runAsync(() async {
      final b =
          t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/subscription_error_panel_$tag.png')
          .writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });
  }
}
