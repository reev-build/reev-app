import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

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

final _dot = find.byKey(const ValueKey('sb.task.unread'));

void main() {
  setUpAll(loadReevTestFonts);

  group('taskUnread', () {
    test('hub marker alone means unread', () {
      expect(taskUnread({'sessionId': 'a', 'unreadAt': 1700000000000}), isTrue);
    });
    test('no marker and no override means read', () {
      expect(taskUnread({'sessionId': 'a'}), isFalse);
      expect(taskUnread({'sessionId': 'a', 'unreadAt': null}), isFalse);
    });
    test('local override marks a session the hub calls read', () {
      expect(taskUnread({'sessionId': 'a', 'unread': true}), isTrue);
    });
  });

  group('withUnread', () {
    test('marks, then drops the flag and the empty entry', () {
      final marked = withUnread(const {}, 'a', unread: true);
      expect(marked, {
        'a': {'unread': true}
      });
      expect(withUnread(marked, 'a', unread: false), isEmpty);
    });
    test('dropping unread keeps the other acknowledged flags', () {
      final cur = {
        'a': {'unread': true, 'pinned': true},
        'b': {'unread': true},
      };
      expect(withUnread(cur, 'a', unread: false), {
        'a': {'pinned': true},
        'b': {'unread': true},
      });
    });
    test('dropping an absent flag leaves the map untouched', () {
      const cur = {
        'a': {'pinned': true}
      };
      expect(identical(withUnread(cur, 'a', unread: false), cur), isTrue);
    });
  });

  testWidgets('summary unreadAt and the local flag both reach the row', (t) async {
    await t.pumpWidget(_wrap(const Text('probe', key: ValueKey('probe'))));
    await t.pump(const Duration(milliseconds: 100));
    final ctx = t.element(find.byKey(const ValueKey('probe')));
    const summaries = [
      {'sessionId': 'a', 'title': 'Fix the login redirect bug', 'unreadAt': 1},
      {'sessionId': 'b', 'title': 'Write release notes'},
    ];
    final rows = sidebarTasksFromSummaries(summaries, const {}, ctx);
    expect([for (final r in rows) r.unread], [true, false]);

    final overridden =
        sidebarTasksFromSummaries(summaries, withUnread(const {}, 'b', unread: true), ctx);
    expect([for (final r in overridden) r.unread], [true, true]);
  });

  testWidgets('changeSummary on the summary reaches the row as added/removed', (t) async {
    await t.pumpWidget(_wrap(const Text('probe', key: ValueKey('probe'))));
    await t.pump(const Duration(milliseconds: 100));
    final ctx = t.element(find.byKey(const ValueKey('probe')));
    final rows = sidebarTasksFromSummaries(
      [
        {
          'sessionId': 'a',
          'title': 'Fix the login redirect bug',
          'changeSummary': {'added': 12, 'removed': 3},
        },
        {'sessionId': 'b', 'title': 'Write release notes'},
        {
          'sessionId': 'c',
          'title': 'Clean only',
          'changeSummary': {'added': 4, 'removed': 0}
        },
      ],
      const {},
      ctx,
    );
    expect([for (final r in rows) (r.added, r.removed)], [(12, 3), (0, 0), (4, 0)]);
  });

  testWidgets('flat list: diff counts render in the diff tokens, absent at zero', (t) async {
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug', added: 12, removed: 3),
      SidebarTask(id: 'b', title: 'Write release notes'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('+12'), findsOneWidget);
    expect(find.text('-3'), findsOneWidget);
    final colors = ReevTheme.zaiDark().extension<ReevColors>()!;
    final added = t.widget<Text>(find.text('+12'));
    final removed = t.widget<Text>(find.text('-3'));
    expect(added.style?.color, colors.diffAdded);
    expect(removed.style?.color, colors.diffRemoved);

    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('+12'), findsNothing);
    expect(find.text('-3'), findsNothing);
  });

  testWidgets('remote badge: shown for an unavailable remote workspace only', (t) async {
    const badge = ValueKey('sb.task.remoteUnavailable');
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug', remoteUnavailable: true),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(badge), findsOneWidget);
    // Words stay reachable on a phone (no hover): long-press tooltip plus the
    // semantics label, both carrying the reference's string.
    expect(t.widget<Tooltip>(find.ancestor(
            of: find.byKey(badge), matching: find.byType(Tooltip))).message,
        'Remote connection unavailable');

    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(badge), findsNothing);
  });

  testWidgets('remote and local rows share a title left edge', (t) async {
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Local row title'),
      SidebarTask(id: 'b', title: 'Remote row title', remoteUnavailable: true),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    final local = t.getTopLeft(find.text('Local row title')).dx;
    final remote = t.getTopLeft(find.text('Remote row title')).dx;
    expect(remote, local);
    // The glyph lives in the fixed leading slot, so it costs the title nothing.
    expect(find.byKey(const ValueKey('sb.task.remoteUnavailable')), findsOneWidget);
  });

  test('remoteUnavailableOf needs a remote identity and a non-online state', () {
    expect(remoteUnavailableOf('remote:box', 'disconnected'), isTrue);
    expect(remoteUnavailableOf('remote:box', 'reconnecting'), isTrue);
    expect(remoteUnavailableOf('remote:box', 'online'), isFalse);
    expect(remoteUnavailableOf('remote:box', null), isFalse);
    expect(remoteUnavailableOf('', 'disconnected'), isFalse);
    expect(remoteUnavailableOf('local:box', 'disconnected'), isFalse);
  });

  testWidgets('mark as unread sits after archive, before copy id, and fires', (t) async {
    var marked = 0;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
          context: ctx,
          taskId: 'a',
          title: 'Fix the login redirect bug',
          onRename: (_) async {},
          onDelete: () async {},
          pinned: true,
          onPin: (_) async {},
          onArchive: () async {},
          onMarkUnread: () => marked++,
        ),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();

    final entry = find.byKey(const ValueKey('taskctx.markUnread'));
    expect(entry, findsOneWidget);
    expect(find.text('Mark as unread'), findsOneWidget);
    final y = t.getTopLeft(entry).dy;
    expect(y, greaterThan(t.getTopLeft(find.byKey(const ValueKey('taskctx.archive'))).dy));
    expect(y, lessThan(t.getTopLeft(find.byKey(const ValueKey('taskctx.copySessionId'))).dy));

    await t.tap(entry);
    await t.pumpAndSettle();
    expect(marked, 1);
    expect(entry, findsNothing);
  });

  testWidgets('copy path sits between mark unread and copy id, and copies', (t) async {
    final copied = <String>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied.add('${(call.arguments as Map)['text']}');
        }
        return null;
      },
    );
    addTearDown(() => t.binding.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, null));

    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
          context: ctx,
          taskId: 'a',
          title: 'Fix the login redirect bug',
          onRename: (_) async {},
          onDelete: () async {},
          onMarkUnread: () {},
          workspacePath: '/home/ahmed/code/reev',
        ),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();

    final copyPath = find.byKey(const ValueKey('taskctx.copyWorkspacePath'));
    expect(copyPath, findsOneWidget);
    expect(find.text('Copy path'), findsOneWidget);
    final y = t.getTopLeft(copyPath).dy;
    expect(y, greaterThan(t.getTopLeft(find.byKey(const ValueKey('taskctx.markUnread'))).dy));
    expect(y, lessThan(t.getTopLeft(find.byKey(const ValueKey('taskctx.copySessionId'))).dy));

    await t.tap(copyPath);
    await t.pumpAndSettle();
    expect(copied, ['/home/ahmed/code/reev']);
  });

  testWidgets('no copy-path entry without a workspace path', (t) async {
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
            context: ctx,
            taskId: 'a',
            title: 'Fix the login redirect bug',
            onRename: (_) async {},
            onDelete: () async {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('taskctx.copyWorkspacePath')), findsNothing);
  });

  testWidgets('no mark-as-unread entry when the surface cannot set it', (t) async {
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
            context: ctx,
            taskId: 'a',
            title: 'Fix the login redirect bug',
            onRename: (_) async {},
            onDelete: () async {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('taskctx.markUnread')), findsNothing);
  });


  for (final scale in [1.6, 2.0]) {
    testWidgets('the diff column grows instead of overflowing at ${scale}x', (t) async {
      t.view.physicalSize = const Size(390 * 3, 844 * 3);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        builder: (c, child) => MediaQuery(
            data: MediaQuery.of(c)
                .copyWith(textScaler: TextScaler.linear(scale), disableAnimations: true),
            child: child!),
        home: Scaffold(
          body: SizedBox(
            width: 390,
            height: 844,
            child: _sidebar(const [
              SidebarTask(
                  id: 'a', title: 'Migrate the task index', added: 128, removed: 41, time: '1h'),
            ]),
          ),
        ),
      ));
      await t.pump(const Duration(milliseconds: 200));
      // A fixed 92dp column overflowed the card here: 1.1px at 1.6, 23px at 2.0.
      expect(t.takeException(), isNull);
      final removed = t.getRect(find.text('-41'));
      expect(removed.right, lessThanOrEqualTo(378.5)); // card inner right edge
      expect(removed.right - removed.left, greaterThan(0));
    });
  }

  testWidgets('flat list: dot appears with the flag and clears without it', (t) async {
    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsNothing);

    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug', unread: true),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsOneWidget);

    await t.pumpWidget(_wrap(_sidebar(const [
      SidebarTask(id: 'a', title: 'Fix the login redirect bug'),
    ])));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsNothing);
  });

  testWidgets('grouped list: dot appears with the flag and clears without it', (t) async {
    List<SidebarProject> projects(bool unread) => [
          SidebarProject(id: 'p1', name: 'reev-app', tasks: [
            SidebarTask(id: 'a', title: 'Fix the login redirect bug', unread: unread),
            const SidebarTask(id: 'b', title: 'Write release notes'),
          ]),
        ];
    await t.pumpWidget(_wrap(_sidebar(const [], projects: projects(false))));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsNothing);

    await t.pumpWidget(_wrap(_sidebar(const [], projects: projects(true))));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsOneWidget);

    await t.pumpWidget(_wrap(_sidebar(const [], projects: projects(false))));
    await t.pump(const Duration(milliseconds: 100));
    expect(_dot, findsNothing);
  });
}
