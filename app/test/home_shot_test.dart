import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/conversation_screen.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
import 'package:reev_app/shell/mobile_header.dart';
import 'package:reev_app/shell/access_mode.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show AccessModeDropdown, AccessModeTrigger, ApprovalMode, PaneStrings;
import 'package:reev_state/reev_state.dart';

import 'support.dart';

/// WS transport that records commands and accepts them, never connecting.
class RecordingWsTransport extends ReevWsConversationTransport {
  RecordingWsTransport()
      : super(ReevWsClient(
          ReevWsConfig(
              uri: Uri.parse('wss://example.invalid/ws'),
              token: 't',
              clientId: 'c'),
          connector: (uri, headers) =>
              throw StateError('offline test transport'),
        ));
  final sent = <(String, String?, Map<String, dynamic>)>[];
  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async {
    sent.add((type, sessionId, payload));
    return CommandAckResult(commandId ?? 'cmd-1', 'accepted', 1);
  }
}

ReevComposerCommands cmds(ReevWsConversationTransport tr) =>
    ReevComposerCommands(tr,
        attachments: (id) => throw StateError('no attachments in test'));


void main() {
  setUpAll(loadReevTestFonts);
  for (final loc in ['en', 'ar']) {
    testWidgets('home shot 360x800 dpr3 $loc dark', (t) async {
      t.view.physicalSize = const Size(1080, 2400);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      final tr = RecordingWsTransport();
      await t.pumpWidget(ProviderScope(
        overrides: [
          localeProvider.overrideWith((_) => Locale(loc)),
          modelCatalogProvider.overrideWithValue(const ModelCatalog(
              [ProviderOption('deepseek', 'DeepSeek')], [
            ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
                thoughtLevels: ['Off', 'On'],
                thoughtValues: ['off', 'on'],
                defaultThought: 'on')
          ])),
          activeWorkspaceIdProvider.overrideWith((_) => 'ws-1'),
          composerCommandsProvider.overrideWithValue(cmds(tr)),
          composerPortProvider.overrideWithValue(FakePort()),
          conversationTransportProvider.overrideWithValue(tr),
          activeComposerBaseProvider.overrideWith((_) => (
                workspace: const WorkspaceKey('/w'),
                scope: const ComposerScope('mobile', 'host', null),
              )),
        ],
        child: MaterialApp(
          theme: ReevTheme.zaiDark(),
          locale: Locale(loc),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: const [
            ...ReevL10n.localizationsDelegates,
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Builder(builder: (context) => Scaffold(
            body: RepaintBoundary(
              key: const Key('shot'),
              child: MediaQuery(
               data: MediaQuery.of(context).copyWith(
                   padding: const EdgeInsets.only(top: 38),
                   viewPadding: const EdgeInsets.only(top: 38)),
               child: Stack(children: [
                Positioned.fill(child: HomeScreen(
                composerKey: const ComposerKey(
                    WorkspaceKey('/w'), ComposerScope('mobile', 'host', null), null),
                onManageModels: () {},
                // STUB: the real access-mode trigger is a hand icon today.
                accessControl: const SizedBox(
                    width: 48, height: 48,
                    child: Center(child: Icon(Icons.gpp_maybe_outlined,
                        size: 20, color: Color(0xFFE08030)))),
                onBrowseFolder: () {},
                onOpenAutomations: () {},
                greetingClock: () => DateTime(2026, 1, 1, 11, 26),
                )),
                MobileHeaderControls(
                  sidebarOpen: false,
                  sidePaneOpen: false,
                  onToggleSidebar: () {},
                  onNewTask: () {},
                  onToggleSidePane: () {},
                  onToggleTerminal: () {},
                ),
               ]),
              ),
            ),
          )),
        ),
      ));
      for (var i = 0; i < 6; i++) {
        await t.pump(const Duration(milliseconds: 100));
      }
      for (final w in t.widgetList<Text>(find.byType(Text))) { if ((w.data ?? '').contains('deepseek') || w.data=='On') { final r = t.getRect(find.byWidget(w)); debugPrint('TXT ${w.data} $r ${w.style?.color}'); } }
      await t.runAsync(() async {
        final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
        final img = await b.toImage(pixelRatio: 3);
        final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
        File('/tmp/shot/home_${loc}_360x800_dpr3.png').writeAsBytesSync(bytes!.buffer.asUint8List());
      });
    });
  }
}
