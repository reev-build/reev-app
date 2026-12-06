import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/code_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';
import 'package:reev_git/reev_git.dart';

const _source = 'void main() {\n  print(1);\n  print(2);\n}\n';

/// The one host call the code pane makes, answered from [answer].
HostRpc _rpc(Future<Object?> Function() answer) =>
    (method, params) => answer();

Future<Object?> _file(
  String content, {
  bool binary = false,
  bool truncated = false,
}) async => <String, dynamic>{
  'path': '/w/lib/main.dart',
  'content': binary ? '' : content,
  'offset': 0,
  'bytesRead': content.length,
  'totalBytes': content.length,
  'truncated': truncated,
  'isBinary': binary,
  'revision': 'r1',
};

Widget _app(Widget child) => ProviderScope(
  child: MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: const Locale('en'),
    supportedLocales: AppL10n.supportedLocales,
    localizationsDelegates: AppL10n.delegates,
    home: Scaffold(body: child),
  ),
);

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> phone(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
  }

  testWidgets('a text file renders in the code viewer', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source)))),
    );
    await t.pumpAndSettle();

    expect(find.byType(ReevCodeViewer), findsOneWidget);
    expect(find.text('void main() {'), findsOneWidget);
  });

  testWidgets('find counts the matches and lands on the first', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source)))),
    );
    await t.pumpAndSettle();

    await t.tap(find.byKey(const Key('pane-codeFind')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'print');
    await t.pumpAndSettle();

    expect(find.text('1 of 2'), findsOneWidget);

    await t.tap(find.byKey(const Key('pane-codeFindNext')));
    await t.pumpAndSettle();
    expect(find.text('2 of 2'), findsOneWidget);
  });

  testWidgets('a query with no hits says so instead of counting zero', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source)))),
    );
    await t.pumpAndSettle();

    await t.tap(find.byKey(const Key('pane-codeFind')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'nothinghere');
    await t.pumpAndSettle();

    expect(find.text('No matches'), findsOneWidget);
  });

  testWidgets('a binary file says so instead of showing an empty editor', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        CodePane(path: '/w/logo.png', rpc: _rpc(() => _file('', binary: true))),
      ),
    );
    await t.pumpAndSettle();

    expect(
      find.text(
        'This file looks like binary data and cannot be previewed as code yet.',
      ),
      findsOneWidget,
    );
    expect(find.byType(ReevCodeViewer), findsNothing);
  });

  testWidgets('a truncated read says the view is partial', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        CodePane(
          path: '/w/big.dart',
          rpc: _rpc(() => _file(_source, truncated: true)),
        ),
      ),
    );
    await t.pumpAndSettle();

    expect(find.textContaining('256 KB'), findsOneWidget);
  });

  testWidgets('a failed read is an error with a retry that re-reads', (
    t,
  ) async {
    await phone(t);
    var attempt = 0;
    final rpc = _rpc(() async {
      if (++attempt == 1) throw 'hub refused the read';
      return _file(_source);
    });
    await t.pumpWidget(_app(CodePane(path: '/w/lib/main.dart', rpc: rpc)));
    await t.pumpAndSettle();

    expect(find.textContaining('hub refused the read'), findsOneWidget);
    expect(find.byType(ReevCodeViewer), findsNothing);

    await t.tap(find.text('Retry'));
    await t.pumpAndSettle();

    expect(find.byType(ReevCodeViewer), findsOneWidget);
    expect(attempt, 2);
  });

  test('a code tab is keyed by path and shows as a code-viewer tab', () {
    final tab = PaneTab.code(
      '/w/lib/main.dart',
      source: GitChangeSourceId.staged,
    );
    expect(tab.kind, PaneTabKind.code);
    expect(tab.id, 'code:/w/lib/main.dart');
    expect(tab.title, 'main.dart');
    expect(tab.changeSource, GitChangeSourceId.staged);
    expect(tab.toStrip().type, SidePaneTabType.codeViewer);
  });
}
