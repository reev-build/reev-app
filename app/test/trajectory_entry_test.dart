// The entry point, end to end: the task menu's model trajectory row opens the sheet on records
// that came out of `session/trajectory`, mapped by the production mapper.
//
// app/test/fixtures/trajectory_turn.json is the read command's own answer for one engine turn (how
// it was produced is in model_trajectory_shot_test.dart). This is the test the row needs: a row
// that is drawn but opens nothing, and a sheet that opens empty because the mapper read field names
// the host does not send, both pass a test that only asserts the row exists.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/src/logic/trajectory_json.dart';
import 'package:reev_session_pane/src/widgets/trajectory_sheet.dart';

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('the menu row opens the sheet on the read answer', (t) async {
    t.view.physicalSize = const Size(1170, 2532);
    t.view.devicePixelRatio = 3;
    final answer =
        jsonDecode(File('test/fixtures/trajectory_turn.json').readAsStringSync()) as Map;
    final records = trajectoryRecordsFromJson({'records': answer['records']});

    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: Builder(
        builder: (ctx) => Scaffold(
          body: Center(
            child: FilledButton(
              // The wiring connected_sidebar.dart does: read the session's calls, map them, show.
              onPressed: () => showTaskActionsSheet(
                context: ctx,
                taskId: 's1',
                title: 'اقرأ ملف الشريط الجانبي',
                onRename: (_) async {},
                onModelTrajectory: () => ModelTrajectorySheet.show(ctx,
                    records: records, truncated: answer['truncated'] == true),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 50));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('taskctx.modelTrajectory')), findsOneWidget,
        reason: 'the row the reference draws, before it is tapped');
    await t.tap(find.byKey(const ValueKey('taskctx.modelTrajectory')));
    await t.pumpAndSettle();

    // The sheet, drawn from the read command's records: one card per call, the model and the token
    // total the host reported.
    expect(find.text('Model trajectory'), findsOneWidget);
    expect(find.text('Main session'), findsNWidgets(2));
    expect(find.textContaining('25,856'), findsOneWidget);

    // The first call opens on the request that went out and the tool call it answered with.
    await t.tap(find.text('Main session').first);
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('echo'), findsWidgets);
    expect(find.textContaining('/w/lib/sidebar/sidebar.dart'), findsOneWidget);

    await t.pumpWidget(const SizedBox());
  });
}
