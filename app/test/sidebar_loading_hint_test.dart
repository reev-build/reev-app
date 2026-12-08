import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// The first load says it is loading. The reference draws a spinner and
/// "Loading tasks..." (TaskListLoadingHint.tsx:8-11 at 82a618d4, used at
/// TaskList.tsx:452-453); ours drew a blank 40dp box with only a semantics
/// label (report row 133).

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSidebar _sidebar({bool loading = false}) => ReevSidebar(
      tasks: const [],
      projects: const [],
      loading: loading,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

void main() {
  testWidgets('the first load draws a spinner and says what it is doing',
      (t) async {
    await t.pumpWidget(_wrap(_sidebar(loading: true)));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(find.text('Loading tasks...'), findsOneWidget);
  });

  testWidgets('a loaded list shows neither', (t) async {
    await t.pumpWidget(_wrap(_sidebar()));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byType(CircularProgressIndicator), findsNothing);
    expect(find.text('Loading tasks...'), findsNothing);
  });
}
