import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/blame_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_git/reev_git.dart';

const _path = '/w/lib/shell/repository.dart';

/// Answers the blame call and the file read the code viewer makes.
class _Hub {
  _Hub({this.lines = 2, this.fail = false, this.longLine = false});
  final int lines;
  final bool fail;
  final bool longLine;
  final blamePaths = <String>[];

  Future<Object?> call(String method, Map<String, dynamic> params) async {
    if (method.endsWith('/blame')) {
      blamePaths.add('${params['path']}');
      if (fail) throw 'hub said no';
      return [
        for (var i = 0; i < lines; i++)
          {
            'line': i + 1,
            'hash': i == 0 ? '0' * 40 : 'abc1234def5678',
            'author': i == 0 ? 'Ahmed' : 'Layla',
            'text': i == 0
                ? (longLine ? _longLine : '  final changes = 1;')
                : '  return changes;',
            'summary': i == 0 ? 'wip' : 'feat: the repository reads changes',
            'boundary': false,
          },
      ];
    }
    // The code viewer's file read.
    return <String, dynamic>{
      'path': params['path'],
      'content': 'final changes = 1;\nreturn changes;\n',
      'offset': 0,
      'bytesRead': 35,
      'totalBytes': 35,
      'truncated': false,
      'isBinary': false,
      'revision': 'r1',
    };
  }
}

/// One line far longer than the pane, so a clipping row and a wrapping row
/// are told apart by the row's own height.
const _longLine =
    '    final changes = await service.getChanges(workspacePath, includeStaged: true, includeUntracked: true, includeConflicted: true);';

class _FakeGit extends RpcGitService {
  _FakeGit() : super((m, p) async => throw UnimplementedError(m));
}

Widget _pane(_Hub hub, PaneTab tab) => ProviderScope(
  overrides: [
    activeWorkspacePathProvider.overrideWithValue('/w'),
    gitServiceProvider.overrideWithValue(_FakeGit()),
    hostRpcProvider.overrideWithValue(hub.call),
    paneTabsProvider.overrideWith((ref) {
      final n = PaneTabsNotifier();
      n.open(tab);
      return n;
    }),
  ],
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: const Locale('en'),
    supportedLocales: AppL10n.supportedLocales,
    localizationsDelegates: AppL10n.delegates,
    home: const Scaffold(body: WorkspaceSidePane()),
  ),
);

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  testWidgets('blame shows who wrote each line', (t) async {
    await phone(t);
    final hub = _Hub();
    await t.pumpWidget(_pane(hub, PaneTab.blame(_path)));
    await t.pumpAndSettle();

    expect(find.byType(BlamePane), findsOneWidget);
    expect(hub.blamePaths, [_path]);
    expect(find.textContaining('Layla'), findsOneWidget);
    expect(
      find.textContaining('feat: the repository reads changes'),
      findsOneWidget,
    );
    // The all-zero hash is git's mark for a line nobody committed.
    expect(find.textContaining('Not committed yet'), findsOneWidget);
  });

  testWidgets('a failed blame read says why instead of an empty file', (
    t,
  ) async {
    await phone(t);
    final hub = _Hub(fail: true);
    await t.pumpWidget(_pane(hub, PaneTab.blame(_path)));
    await t.pumpAndSettle();

    expect(find.textContaining('hub said no'), findsOneWidget);
    // The empty state would read as "this file has no lines".
    expect(find.text('No lines to show.'), findsNothing);
  });

  testWidgets('an empty file says it has no lines', (t) async {
    await phone(t);
    final hub = _Hub(lines: 0);
    await t.pumpWidget(_pane(hub, PaneTab.blame(_path)));
    await t.pumpAndSettle();

    expect(find.text('No lines to show.'), findsOneWidget);
  });

  testWidgets('a long line wraps instead of running off the pane', (t) async {
    await phone(t);
    final hub = _Hub(longLine: true);
    await t.pumpWidget(_pane(hub, PaneTab.blame(_path)));
    await t.pumpAndSettle();

    final line = find.text(_longLine);
    expect(line, findsOneWidget);
    // A single 20 px row would mean the line was cut at the pane edge.
    expect(t.getSize(line).height, greaterThan(20));
  });

  testWidgets('the code viewer opens blame for the same file', (t) async {
    await phone(t);
    final hub = _Hub();
    await t.pumpWidget(_pane(hub, PaneTab.code(_path)));
    await t.pumpAndSettle();
    expect(find.byType(BlamePane), findsNothing);

    await t.tap(find.byKey(const Key('pane-codeBlame')));
    await t.pumpAndSettle();

    expect(find.byType(BlamePane), findsOneWidget);
    expect(hub.blamePaths, [_path]);
  });
}
