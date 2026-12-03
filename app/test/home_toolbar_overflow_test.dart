import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/screens/home_screen.dart';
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
  for (final withModel in [false, true]) for (final loc in ['en', 'ar']) {
    for (final w in [320.0, 360.0, 412.0]) {
      for (final scale in [1.0, 1.3, 1.6]) {
        testWidgets('toolbar no overflow model=$withModel $loc w=$w scale=$scale', (t) async {
          t.view.physicalSize = Size(w, 800);
          t.view.devicePixelRatio = 1;
          addTearDown(t.view.reset);
          final tr = RecordingWsTransport();
          await t.pumpWidget(ProviderScope(
            overrides: [
              localeProvider.overrideWith((_) => Locale(loc)),
              if (withModel)
                modelCatalogProvider.overrideWithValue(const ModelCatalog(
                  [ProviderOption('zai', 'Z.ai Coding Plan Provider')],
                  [ModelOption('zai', 'glm', 'GLM-4.6-Long-Name-Experimental-Preview',
                      thoughtLevels: ['Off', 'Low', 'High'])],
                )),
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
              builder: (c, child) => MediaQuery(
                  data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
                  child: child!),
              home: Scaffold(
                body: HomeScreen(
                  composerKey: const ComposerKey(WorkspaceKey('/w'),
                      ComposerScope('mobile', 'host', null), null),
                  onManageModels: () {},
                  onOpenAutomations: () {},
                  accessControl: const SizedBox(
                      width: 48, height: 48, child: Icon(Icons.back_hand_outlined)),
                  greetingClock: () => DateTime(2026, 1, 1, 15),
                ),
              ),
            ),
          ));
          for (var i = 0; i < 6; i++) {
            await t.pump(const Duration(milliseconds: 100));
          }
          expect(t.takeException(), isNull);
        });
      }
    }
  }
}
