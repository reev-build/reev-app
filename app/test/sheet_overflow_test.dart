// The short-screen rule for bottom sheets.
//
// A sheet whose height comes from a fixed row count overflows as soon as the
// screen is short - landscape, or the phone with the keyboard up, where a plain
// showModalBottomSheet caps at 9/16 of the height. The task-action sheet did
// exactly that (41px at 800x600) the moment it gained two rows, and nothing in
// the tree would have caught it except the one wiring test that happened to
// open it.
//
// So this mounts the app's sheets at 640x360 and lets a RenderFlex overflow fail
// the test. A sheet that builds its height from its content passes; a sheet that
// counts rows fails here instead of on his phone. A new sheet belongs in this
// file.
//
// The fix for a failure is a scroll view inside the sheet (see
// showTaskActionsSheet), not a smaller row: the rows are already at the 44pt
// minimum, and shrinking them trades one defect for another.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/client_actions.dart' show ModelSetupSheet;
import 'package:reev_app/sidebar/sidebar_sort.dart';
import 'package:reev_app/sidebar/sidebar_view.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// 640x360 is the landscape case, and the height his keyboard leaves on a 6.4"
/// phone. A bottom sheet gets 9/16 of it: 202pt.
const Size _short = Size(640, 360);

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

/// Opens one sheet on the short surface and lets its layout errors surface.
Future<void> _openShort(WidgetTester t, void Function(BuildContext) open) async {
  t.view.physicalSize = _short;
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  await t.pumpWidget(_wrap(Builder(
    builder: (ctx) => FilledButton(
      key: const ValueKey('open-sheet'),
      onPressed: () => open(ctx),
      child: const Text('open'),
    ),
  )));
  await t.pump(const Duration(milliseconds: 100));
  await t.tap(find.byKey(const ValueKey('open-sheet')));
  await t.pumpAndSettle();
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('task actions sheet fits a 360pt-tall screen', (t) async {
    await _openShort(
      t,
      (ctx) => showTaskActionsSheet(
        context: ctx,
        taskId: 's1',
        title: 'Fix the login redirect bug on mobile',
        onRename: (_) async {},
        onDelete: () async {},
        onPin: (_) async {},
        onArchive: () async {},
        onMarkUnread: () {},
        onOpenInFileManager: () {},
        onGoToConfig: () {},
        workspacePath: '/data/workspace',
      ),
    );
    // The last row is reachable by scrolling rather than clipped away.
    expect(find.byKey(const ValueKey('taskctx.rename')), findsOneWidget);
  });

  testWidgets('sidebar view and sort sheet fits a 360pt-tall screen', (t) async {
    await _openShort(
      t,
      (ctx) => showSidebarViewSheet(
        context: ctx,
        current: SidebarView.projects,
        sort: SidebarSort.manual,
        onPick: (_) {},
        onSort: (_) {},
      ),
    );
  });

  testWidgets('model setup sheet fits a 360pt-tall screen', (t) async {
    await _openShort(
      t,
      (ctx) => showModalBottomSheet<void>(
        context: ctx,
        showDragHandle: true,
        builder: (_) => const ModelSetupSheet(),
      ),
    );
  });
}
