import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// A failed sessions-index refresh must not take the sidebar away. The
/// reference renders the error as a `role="alert"` line inside the list area
/// and keeps the rows it already has
/// (packages/ui/src/project-sidebar/index.tsx:419-423 at 82a618d4).

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSidebar _sidebar(List<SidebarTask> tasks, {bool indexError = false, VoidCallback? onRetry}) =>
    ReevSidebar(
      tasks: tasks,
      projects: const [],
      indexError: indexError,
      onRetry: onRetry,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

const _rows = [
  SidebarTask(id: 'a', title: 'Fix the login redirect bug'),
  SidebarTask(id: 'b', title: 'Write release notes'),
];

void main() {
  testWidgets('an index error keeps the loaded rows and adds the notice', (t) async {
    var retried = 0;
    await t.pumpWidget(_wrap(_sidebar(_rows, indexError: true, onRetry: () => retried++)));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    // The sessions that loaded are still on screen: the error is a notice,
    // not a replacement for the list.
    expect(find.byKey(const ValueKey('sb.task.a')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.task.b')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.indexError')), findsOneWidget);
    expect(find.text('Remote connection unavailable'), findsOneWidget);

    await t.tap(find.byKey(const ValueKey('sb.indexRetry')));
    expect(retried, 1);
  });

  testWidgets('a healthy index shows no notice', (t) async {
    await t.pumpWidget(_wrap(_sidebar(_rows)));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(const ValueKey('sb.task.a')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.indexError')), findsNothing);
  });
}
