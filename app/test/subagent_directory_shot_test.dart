import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/subagent_directory_pane.dart';
import 'package:reev_app/shell/subagents_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

/// Renders the subagent directory in both themes and both locales for
/// inspection. Not a golden: the PNGs are written to /tmp/shot and never
/// compared.
Future<Object?> _rpc(String m, Map<String, dynamic> p) async {
  if (m == 'host/subagent-runs/list') {
    final now = DateTime.now().millisecondsSinceEpoch;
    return {
      'runs': [
        {
          'id': 'r1',
          'name': 'Map the settings lane',
          'state': 'running',
          'childSessionId': 'c1',
          'parentSessionId': 'p1',
          'startedAt': now - 4 * 60000,
        },
        {
          'id': 'r2',
          'name': 'Check the composer goldens',
          'state': 'pending',
          'childSessionId': 'c2',
          'parentSessionId': 'p1',
          'startedAt': now - 9 * 60000,
        },
        {
          'id': 'r3',
          'name': 'Dig through the runtime logs',
          'state': 'done',
          'childSessionId': 'c3',
          'parentSessionId': 'p1',
          'endedAt': now - 2 * 3600000,
        },
        {
          'id': 'r4',
          'name': 'Rewrite the parser',
          'state': 'failed',
          'childSessionId': 'c4',
          'parentSessionId': 'p1',
          'endedAt': now - 26 * 3600000,
        },
        {
          'id': 'r5',
          'name': 'Old cancelled sweep',
          'state': 'stopped',
          'childSessionId': 'c5',
          'parentSessionId': 'p1',
          'endedAt': now - 3 * 86400000,
        },
      ]
    };
  }
  if (m == 'host/subagent-runs/policyGet') return {'thresholdPct': 40};
  return null;
}

void main() {
  setUpAll(loadReevTestFonts);

  for (final theme in ['dark', 'light']) {
    for (final locale in ['en', 'ar']) {
      testWidgets('directory shot $theme $locale', (t) async {
        t.view.physicalSize = const Size(390 * 2, 844 * 2);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(ProviderScope(
          overrides: [hostRpcProvider.overrideWith((_) => _rpc)],
          child: MaterialApp(
            debugShowCheckedModeBanner: false,
            locale: Locale(locale),
            supportedLocales: const [Locale('en'), Locale('ar')],
            localizationsDelegates: AppL10n.delegates,
            theme: theme == 'dark' ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
            home: RepaintBoundary(
              key: const Key('shot'),
              child: Scaffold(
                body: SafeArea(
                  child: SubagentDirectoryPane(
                    parentSessionId: 'p1',
                    onOpenChild: (_) {},
                  ),
                ),
              ),
            ),
          ),
        ));
        for (var i = 0; i < 6; i++) {
          await t.pump(const Duration(milliseconds: 100));
        }
        // One child's live phase, as the engine's state/updated delivers it.
        final c = ProviderScope.containerOf(
            t.element(find.byType(SubagentDirectoryPane)));
        c.read(subagentRunsProvider.notifier).handleEvent(ReevEvent(
            'host/event', {
          'channel': 'zcode-session',
          'event': 'state/updated',
          'data': {'sessionId': 'c1', 'phase': 'running', 'queueLength': 2},
        }));
        for (var i = 0; i < 4; i++) {
          await t.pump(const Duration(milliseconds: 100));
        }
        await t.runAsync(() async {
          final b =
              t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
          final img = await b.toImage(pixelRatio: 1);
          final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
          Directory('/tmp/shot').createSync(recursive: true);
          File('/tmp/shot/subagent_directory_${theme}_$locale.png')
              .writeAsBytesSync(bytes!.buffer.asUint8List());
        });
        expect(t.takeException(), isNull);
      });
    }
  }
}
