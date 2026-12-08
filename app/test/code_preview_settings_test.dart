import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/code_pane.dart';
import 'package:reev_app/shell/diff_pane.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/settings_prefs.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_settings/reev_settings.dart'
    show kCodeFontSizeDefault, kCodeFontSizeMax, kCodeFontSizeMin;
import 'package:reev_state/reev_state.dart';

const _source = 'void main() {\n  print(1);\n}\n';

const _patch = '''diff --git a/lib/main.dart b/lib/main.dart
index 111..222 100644
--- a/lib/main.dart
+++ b/lib/main.dart
@@ -1,3 +1,4 @@
 void main() {
-  print('a');
+  print('b');
+  print('c');
 }
''';

/// The one host call the code pane makes, answered from [answer].
HostRpc _rpc(Future<Object?> Function() answer) => (method, params) => answer();

Future<Object?> _file(String content) async => <String, dynamic>{
  'path': '/w/lib/main.dart',
  'content': content,
  'offset': 0,
  'bytesRead': content.length,
  'totalBytes': content.length,
  'truncated': false,
  'isBinary': false,
  'revision': 'r1',
};

/// Only getDiff is real: the diff pane has no business calling anything else.
class _FakeGit implements GitService {
  @override
  Future<GitDiffResult> getDiff(String w, String p, GitChangeSourceId s) async =>
      GitDiffResult(
        path: p,
        availability: GitDiffAvailability.patch,
        patch: _patch,
      );

  @override
  dynamic noSuchMethod(Invocation i) =>
      throw UnimplementedError('${i.memberName} is not used by the diff pane');
}

Widget _app(Widget child, {List<Override> overrides = const []}) =>
    ProviderScope(
      overrides: overrides,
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

  group('stored Appearance > Code switches', () {
    test('no stored blob leaves the surfaces on the widgets own defaults', () {
      final p = loadCodePreviewPrefs(MemoryKvStore());
      expect(p.fontSize, kCodeFontSizeDefault);
      expect(p.showLineNumbers, isTrue);
      expect(p.wrapLongLines, isFalse);
    });

    test('a stored blob is what the surfaces read', () {
      final kv = MemoryKvStore()
        ..setItem(
          settingsPrefsKey,
          '{"codeFontSize":16,"showLineNumbers":false,"wrapLongLines":true}',
        );
      final p = loadCodePreviewPrefs(kv);
      expect(p.fontSize, 16);
      expect(p.showLineNumbers, isFalse);
      expect(p.wrapLongLines, isTrue);
    });

    test('a damaged blob does not take the surfaces down with it', () {
      final kv = MemoryKvStore()..setItem(settingsPrefsKey, 'not json');
      final p = loadCodePreviewPrefs(kv);
      expect(p.fontSize, kCodeFontSizeDefault);
      expect(p.showLineNumbers, isTrue);
      expect(p.wrapLongLines, isFalse);
    });

    test('the size is the reference\'s default over the reference\'s range', () {
      // codePreviewSettings.ts:18-24 and the store clamp at index.ts:104-107.
      expect(kCodeFontSizeDefault, 12);
      expect(kCodeFontSizeMin, 12);
      expect(kCodeFontSizeMax, 20);
    });

    test('a stored size below the range comes back at the minimum', () {
      final kv = MemoryKvStore()
        ..setItem(settingsPrefsKey, '{"codeFontSize":11}');
      expect(loadCodePreviewPrefs(kv).fontSize, kCodeFontSizeMin);
    });

    test('a stored size above the range comes back at the maximum', () {
      final kv = MemoryKvStore()
        ..setItem(settingsPrefsKey, '{"codeFontSize":40}');
      expect(loadCodePreviewPrefs(kv).fontSize, kCodeFontSizeMax);
    });

  });

  testWidgets('the code viewer draws numbers and clips until a switch says '
      'otherwise', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source)))),
    );
    await t.pumpAndSettle();

    expect(find.text('1'), findsOneWidget);
    final line = t.widget<Text>(find.text('void main() {'));
    expect(line.softWrap, isFalse);
    expect(line.maxLines, 1);
    expect(line.textSpan?.style?.fontSize, kCodeFontSizeDefault);
  });

  testWidgets('the code viewer follows show-line-numbers and wrap-long-lines', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source))),
        overrides: [
          codeFontSizeProvider.overrideWith((_) => 16),
          codeShowLineNumbersProvider.overrideWith((_) => false),
          codeWrapLongLinesProvider.overrideWith((_) => true),
        ],
      ),
    );
    await t.pumpAndSettle();

    expect(find.text('1'), findsNothing);
    final line = t.widget<Text>(find.text('void main() {'));
    expect(line.softWrap, isTrue);
    expect(line.maxLines, isNull);
    expect(line.textSpan?.style?.fontSize, 16);
  });

  testWidgets('the diff body keeps numbers and no wrap by default', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        DiffPane(
          path: '/w/lib/main.dart',
          changeSource: GitChangeSourceId.staged,
          workspacePath: '/w',
          service: _FakeGit(),
        ),
      ),
    );
    await t.pumpAndSettle();

    final list = t.widget<DiffListView>(find.byType(DiffListView));
    expect(list.showLineNumbers, isTrue);
    expect(list.wrapLongLines, isFalse);
    expect(list.fontSize, kCodeFontSizeDefault);
  });

  testWidgets('the diff body follows show-line-numbers and wrap-long-lines', (
    t,
  ) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        DiffPane(
          path: '/w/lib/main.dart',
          changeSource: GitChangeSourceId.staged,
          workspacePath: '/w',
          service: _FakeGit(),
        ),
        overrides: [
          codeFontSizeProvider.overrideWith((_) => 16),
          codeShowLineNumbersProvider.overrideWith((_) => false),
          codeWrapLongLinesProvider.overrideWith((_) => true),
        ],
      ),
    );
    await t.pumpAndSettle();

    final list = t.widget<DiffListView>(find.byType(DiffListView));
    expect(list.showLineNumbers, isFalse);
    expect(list.wrapLongLines, isTrue);
    expect(list.fontSize, 16);
  });

  testWidgets('the top of the range reaches the code viewer', (t) async {
    await phone(t);
    await t.pumpWidget(
      _app(
        CodePane(path: '/w/lib/main.dart', rpc: _rpc(() => _file(_source))),
        overrides: [codeFontSizeProvider.overrideWith((_) => kCodeFontSizeMax)],
      ),
    );
    await t.pumpAndSettle();

    final line = t.widget<Text>(find.text('void main() {'));
    expect(line.textSpan?.style?.fontSize, kCodeFontSizeMax);
  });
}
