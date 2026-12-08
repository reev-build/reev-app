import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// The flat task list shows the row's relative time. The reference always
/// draws one on a row (TaskListItem.tsx:442, at :779 and :873 at 82a618d4); the
/// grouped row carried it (reev_sidebar.dart:268-275) and the flat list
/// dropped it (report row 136).

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSidebar _sidebar(List<SidebarTask> tasks) => ReevSidebar(
      tasks: tasks,
      projects: const [],
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

void main() {
  testWidgets('a row with a time draws it', (t) async {
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug', time: '2h'),
      SidebarTask(id: 'b', title: 'Write release notes'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(find.byKey(const ValueKey('sb.task.time')), findsOneWidget);
    expect(find.text('2h'), findsOneWidget);
  });

  testWidgets('a row without a time draws none', (t) async {
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'b', title: 'Write release notes'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(const ValueKey('sb.task.time')), findsNothing);
  });
}
