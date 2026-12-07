import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';

/// A session blocked on a model question has to be marked too, and an
/// auto-resolving prompt has to show its countdown.
///
/// Reference: packages/ui/src/TaskInteractionBadge.tsx:16,39-70 at 82a618d4 -
/// kind "permission" | "userInput", where userInput carries countdownProgress
/// from autoResolution (visibleAt..deadlineAt) and is drawn as a fill.
/// Ours read only the status string, which the engine reports for a tool
/// Allow/Deny and not for a question, so a question left the row unmarked.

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

final _needsYou = find.byKey(const ValueKey('sb.task.needsYou'));
final _needsInput = find.byKey(const ValueKey('sb.task.needsInput'));
final _ring = find.byKey(const ValueKey('sb.task.countdown'));
final _spinner = find.byType(CircularProgressIndicator);

/// A session summary as the hub sends it (reev-index/src/types.rs:87-94).
Map<String, dynamic> _summary(String status, {Map<String, dynamic>? pending}) => {
      'sessionId': 'q',
      'title': 'Refactor the parser',
      'status': status,
      'pendingInteraction': ?pending,
    };

void main() {
  testWidgets('taskOf marks a session blocked on a model question', (t) async {
    late SidebarTask question, permission, plain;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      question = taskOf(
          _summary('running', pending: {'interactionId': 'i1', 'kind': 'userInput', 'toolName': 'AskUserQuestion'}),
          c);
      permission = taskOf(
          _summary('waiting_permission', pending: {'interactionId': 'i2', 'kind': 'permission', 'toolName': 'Bash'}),
          c);
      plain = taskOf(_summary('running'), c);
      return const SizedBox();
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(question.waiting, isTrue);
    expect(question.interactionKind, ReevInteractionKind.userInput);
    // The engine has no status for a question, so the summary still says
    // "running": the glyph has to outrank the spinner, or a session waiting on
    // the user looks like a turn that is still working.
    expect(question.running, isTrue);

    expect(permission.waiting, isTrue);
    expect(permission.interactionKind, ReevInteractionKind.permission);

    expect(plain.waiting, isFalse);
  });

  testWidgets('taskOf reads the auto-resolution window and drops it when snoozed', (t) async {
    late SidebarTask counting, snoozed, hidden;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      counting = taskOf(
          _summary('running', pending: {
            'interactionId': 'i1',
            'kind': 'userInput',
            'autoResolution': {
              'state': 'visibleCountdown',
              'startedAt': 1000.0,
              'visibleAt': 2000.0,
              'deadlineAt': 12000.0,
            },
          }),
          c);
      snoozed = taskOf(
          _summary('running', pending: {
            'interactionId': 'i2',
            'kind': 'userInput',
            'autoResolution': {'state': 'snoozed', 'startedAt': 1000.0, 'snoozedAt': 1500.0},
          }),
          c);
      hidden = taskOf(
          _summary('running', pending: {'interactionId': 'i3', 'kind': 'userInput'}),
          c);
      return const SizedBox();
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(counting.countdownVisibleAtMs, 2000);
    expect(counting.countdownDeadlineAtMs, 12000);

    // A snoozed prompt is still waiting on the user, but its countdown is off.
    expect(snoozed.waiting, isTrue);
    expect(snoozed.countdownVisibleAtMs, isNull);
    expect(snoozed.countdownDeadlineAtMs, isNull);

    expect(hidden.waiting, isTrue);
    expect(hidden.countdownVisibleAtMs, isNull);
  });

  testWidgets('a question row draws the question mark, a permission row the triangle', (t) async {
    await t.pumpWidget(_wrap(Builder(builder: (c) => _sidebar([
          taskOf(_summary('running', pending: {'interactionId': 'i1', 'kind': 'userInput'}),
              c),
          taskOf(_summary('waiting_permission', pending: {'interactionId': 'i2', 'kind': 'permission'}),
              c),
          taskOf(_summary('running'), c),
        ]))));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(_needsInput, findsOneWidget);
    expect(_needsYou, findsOneWidget);
    expect(_spinner, findsOneWidget);
  });

  testWidgets('a question row draws the mark, not the running spinner', (t) async {
    await t.pumpWidget(_wrap(Builder(builder: (c) => _sidebar([
          taskOf(_summary('running', pending: {'interactionId': 'i1', 'kind': 'userInput'}),
              c),
        ]))));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);

    expect(_needsInput, findsOneWidget);
    expect(_spinner, findsNothing);
  });

  testWidgets('an auto-resolving prompt shows its countdown ring', (t) async {
    final now = DateTime.now().millisecondsSinceEpoch;
    await t.pumpWidget(_wrap(Builder(builder: (c) => _sidebar([
          taskOf(
              _summary('running', pending: {
                'interactionId': 'i1',
                'kind': 'userInput',
                'autoResolution': {
                  'state': 'visibleCountdown',
                  'startedAt': (now - 10000).toDouble(),
                  'visibleAt': (now - 5000).toDouble(),
                  'deadlineAt': (now + 5000).toDouble(),
                },
              }),
              c),
        ]))));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(_ring, findsOneWidget);
    expect(_needsInput, findsOneWidget);
  });
}
