import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// The reference's row menu carries three path items in this order
/// (TaskActionMenuContent.tsx:157-185 at 82a618d4): copy path, copy task path,
/// copy log path. We had the first only, because the index summary's derived
/// paths (backend/crates/reev-index/src/types.rs:154-166: sessionFilePath,
/// eventLogPath) were never read. An entry that copies an empty string is worse
/// than no entry, so each one appears only when its path is present.

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

const _workspace = '/home/ahmed/code/reev';
const _transcript = '/home/ahmed/.reev/sessions/s1/messages.jsonl';
const _log = '/home/ahmed/.reev/sessions/s1/events.jsonl';

Future<void> _openSheet(WidgetTester t,
    {String? taskFilePath, String? logFilePath}) async {
  await t.pumpWidget(_wrap(Builder(
    builder: (ctx) => FilledButton(
      onPressed: () => showTaskActionsSheet(
        context: ctx,
        taskId: 's1',
        title: 'Fix the login redirect bug',
        onRename: (_) async {},
        onDelete: () async {},
        workspacePath: _workspace,
        taskFilePath: taskFilePath,
        logFilePath: logFilePath,
      ),
      child: const Text('open'),
    ),
  )));
  await t.pump(const Duration(milliseconds: 100));
  await t.tap(find.text('open'));
  await t.pumpAndSettle();
}

List<String> _captureClipboard(WidgetTester t) {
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
  return copied;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('taskOf carries the two host-derived paths off the summary', (t) async {
    late SidebarTask row, bare;
    await t.pumpWidget(_wrap(Builder(builder: (c) {
      row = taskOf({
        'sessionId': 's1',
        'title': 'Fix the login redirect bug',
        'status': 'running',
        'sessionFilePath': _transcript,
        'eventLogPath': _log,
      }, c);
      bare = taskOf({'sessionId': 's2', 'title': 'Other', 'status': 'idle'}, c);
      return const SizedBox();
    })));
    await t.pump(const Duration(milliseconds: 100));
    expect(t.takeException(), isNull);
    expect(row.sessionFilePath, _transcript);
    expect(row.eventLogPath, _log);
    expect(bare.sessionFilePath, isNull);
    expect(bare.eventLogPath, isNull);
  });

  testWidgets('the menu copies task path and log path, in the reference order',
      (t) async {
    final copied = _captureClipboard(t);
    await _openSheet(t, taskFilePath: _transcript, logFilePath: _log);

    final copyPath = find.byKey(const ValueKey('taskctx.copyWorkspacePath'));
    final copyTask = find.byKey(const ValueKey('taskctx.copyTaskPath'));
    final copyLog = find.byKey(const ValueKey('taskctx.copyLogPath'));
    final copyId = find.byKey(const ValueKey('taskctx.copySessionId'));
    expect(copyTask, findsOneWidget);
    expect(copyLog, findsOneWidget);
    expect(find.text('Copy task path'), findsOneWidget);
    expect(find.text('Copy log path'), findsOneWidget);

    final ys = [
      t.getTopLeft(copyPath).dy,
      t.getTopLeft(copyTask).dy,
      t.getTopLeft(copyLog).dy,
      t.getTopLeft(copyId).dy,
    ];
    expect(ys, orderedEquals([...ys]..sort()));

    await t.tap(copyTask);
    await t.pumpAndSettle();
    expect(copied, [_transcript]);

    await _openSheet(t, taskFilePath: _transcript, logFilePath: _log);
    await t.tap(find.byKey(const ValueKey('taskctx.copyLogPath')));
    await t.pumpAndSettle();
    expect(copied, [_transcript, _log]);
  });

  testWidgets('no path entry when the summary carried no path', (t) async {
    await _openSheet(t);
    expect(find.byKey(const ValueKey('taskctx.copyTaskPath')), findsNothing);
    expect(find.byKey(const ValueKey('taskctx.copyLogPath')), findsNothing);
    // The workspace path entry is unaffected: it comes from the workspace.
    expect(find.byKey(const ValueKey('taskctx.copyWorkspacePath')), findsOneWidget);
  });
}
