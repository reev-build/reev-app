import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// A turn that failed has to say so in the row. The hub reports status 'error'
/// and taskOf turned that into a colour only, while the flat row draws its dot
/// from SidebarTask.error, which nothing ever set: the slot stayed empty and a
/// failed turn looked like a row that never ran. The grouped row hid the gap
/// because it reads the colour.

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

/// The slot's round dot in [color]. The error dot carries no key, and the
/// colour is the assertion that matters here: a dot in another token would be a
/// different state, not a cosmetic difference.
Finder _roundDot(Color color) => find.byWidgetPredicate((w) {
      if (w is! Container) return false;
      final d = w.decoration;
      return d is BoxDecoration && d.shape == BoxShape.circle && d.color == color;
    });

final _spinner = find.byType(CircularProgressIndicator);

void main() {
  testWidgets('taskOf reads status error as the row error flag', (t) async {
    late SidebarTask error, running, idle;
    late Color destructive;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      destructive = c.colors.destructive;
      SidebarTask row(String id, String status) =>
          taskOf({'sessionId': id, 'title': 'Fix the login redirect', 'status': status}, c);
      error = row('e', 'error');
      running = row('r', 'running');
      idle = row('i', 'idle');
      return const SizedBox();
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(error.error, isTrue);
    expect(error.running, isFalse);
    expect(error.statusColor, destructive);

    expect(running.error, isFalse);
    expect(idle.error, isFalse);
  });

  testWidgets('an error row draws the error dot, a running row the spinner', (t) async {
    late Color destructive;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      destructive = c.colors.destructive;
      return _sidebar([
        taskOf({'sessionId': 'e', 'title': 'Turn failed', 'status': 'error'}, c),
        taskOf({'sessionId': 'r', 'title': 'Write release notes', 'status': 'running'}, c),
      ]);
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(_roundDot(destructive), findsOneWidget);
    expect(_spinner, findsOneWidget);
    expect(find.byKey(const ValueKey('sb.task.unread')), findsNothing);
  });
}
