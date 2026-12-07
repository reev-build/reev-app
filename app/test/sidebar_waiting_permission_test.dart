import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// A session blocked on an Allow/Deny answer must not look stopped. The engine
/// already reports the state (`waiting_permission` on state.updated, wire.rs
/// :900-906); these cases pin the two places the app has to carry it: the
/// summary -> SidebarTask mapping, and the 16px leading slot of the row.

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSidebar _sidebar(List<SidebarTask> tasks, {List<SidebarProject> projects = const []}) =>
    ReevSidebar(
      tasks: tasks,
      projects: projects,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

final _glyph = find.byKey(const ValueKey('sb.task.needsYou'));
final _spinner = find.byType(CircularProgressIndicator);

void main() {
  testWidgets('taskOf reads waiting_permission as its own state', (t) async {
    late SidebarTask waiting, running, idle, error;
    late Color warning, brand;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      warning = c.colors.warning;
      brand = c.colors.brand;
      SidebarTask row(String id, String status) =>
          taskOf({'sessionId': id, 'title': 'Fix the login redirect', 'status': status}, c);
      waiting = row('w', 'waiting_permission');
      running = row('r', 'running');
      idle = row('i', 'idle');
      error = row('e', 'error');
      return const SizedBox();
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(waiting.waiting, isTrue);
    // Waiting is not running: the row must not claim the turn is progressing.
    expect(waiting.running, isFalse);
    // ...and it is its own colour, so a list that draws colours still tells it
    // apart from a running turn (brand) and a failed one (destructive).
    expect(waiting.statusColor, warning);
    expect(waiting.statusColor, isNot(brand));

    expect(running.waiting, isFalse);
    expect(idle.waiting, isFalse);
    expect(error.waiting, isFalse);
  });

  testWidgets('a waiting row draws the attention glyph, a running row the spinner', (t) async {
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      return _sidebar([
        taskOf({
          'sessionId': 'w',
          'title': 'Migrate the task index',
          'status': 'waiting_permission',
          // An unanswered prompt outranks unread: the glyph is the whole slot.
          'unread': true,
        }, c),
        taskOf({'sessionId': 'r', 'title': 'Write release notes', 'status': 'running'}, c),
      ]);
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(_glyph, findsOneWidget);
    expect(_spinner, findsOneWidget);
    expect(find.byKey(const ValueKey('sb.task.unread')), findsNothing);
  });

  testWidgets('the glyph clears itself when the answer lands', (t) async {
    Widget frame(String status) => _wrap(Builder(builder: (c) => _sidebar([
          taskOf({'sessionId': 'w', 'title': 'Migrate the task index', 'status': status}, c),
        ])));

    await t.pumpWidget(frame('waiting_permission'));
    await t.pump(const Duration(milliseconds: 100));
    expect(_glyph, findsOneWidget);

    // The engine flips the status back on the same wire line that set it; the
    // row follows the status, so there is no timeout and no local latch to
    // leave the glyph behind.
    await t.pumpWidget(frame('running'));
    await t.pump(const Duration(milliseconds: 100));
    expect(_glyph, findsNothing);
    expect(_spinner, findsOneWidget);
  });

  testWidgets('grouped list: the same glyph in the project rows', (t) async {
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      return _sidebar(const [], projects: [
        SidebarProject(id: 'p1', name: 'reev-app', tasks: [
          taskOf({'sessionId': 'w', 'title': 'Migrate the task index', 'status': 'waiting_permission'}, c),
          taskOf({'sessionId': 'r', 'title': 'Write release notes', 'status': 'running'}, c),
        ]),
      ]);
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(_glyph, findsOneWidget);
  });
}
