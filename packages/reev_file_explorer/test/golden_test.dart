import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import 'fixtures.dart';

const _code = '''import 'package:flutter/widgets.dart';

void main() {
  runApp(const Placeholder());
}''';

final _variants = <(String, ThemeData Function(), TextDirection)>[
  ('light_ltr', lightTheme, TextDirection.ltr),
  ('light_rtl', lightTheme, TextDirection.rtl),
  ('dark_ltr', darkTheme, TextDirection.ltr),
  ('dark_rtl', darkTheme, TextDirection.rtl),
];

ExplorerStrings _s(TextDirection d) => d == TextDirection.rtl ? ExplorerStrings.ar : ExplorerStrings.en;

Future<void> _golden(WidgetTester t, String name) =>
    expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/$name.png'));

void main() {
  for (final (name, theme, dir) in _variants) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('file tree $name x$scale', (t) async {
        t.view.physicalSize = const Size(390, 844) * 2;
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final c = await buildController();
        c.select('$ws/README.md');
        await t.pumpWidget(host(
          FileTree(controller: c, strings: _s(dir), onClose: () {}),
          theme: theme(), dir: dir, scale: scale, width: 390, height: 844,
        ));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        await _golden(t, 'tree_${name}_x$scale');
      });
    }


    testWidgets('arabic names x2.0 390px $name', (t) async {
      t.view.physicalSize = const Size(390, 844) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final src = FakeSource();
      src.fs[ws] = [d('مستندات', 0), f('تقرير-المشروع-النهائي.pdf', 0), f('README.md', 0)];
      src.fs['$ws/مستندات'] = [d('مستندات/المرفقات', 1)];
      src.fs['$ws/مستندات/المرفقات'] = [f('مستندات/المرفقات/تقرير-المشروع-النهائي.pdf', 2)];
      final c = FileTreeController(workspacePath: ws, source: src, searchIndex: fakeIndex);
      await c.init();
      await c.toggle(c.visibleRows.firstWhere((r) => r.name == 'مستندات'));
      c.select('$ws/تقرير-المشروع-النهائي.pdf');
      await t.pumpWidget(host(
        FileTree(controller: c, strings: _s(dir), onClose: () {}),
        theme: theme(), dir: dir, scale: 2.0, width: 390, height: 844,
      ));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await _golden(t, 'tree_arabic_${name}_x2.0');
    });

    testWidgets('code viewer arabic path $name', (t) async {
      t.view.physicalSize = const Size(390, 844) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(host(
        CodeViewerEntry(
          source: viewerSourceForFile('$ws/مستندات/المرفقات/ملاحظات.md'),
          content: const ViewerContent.binary(),
          strings: _s(dir),
          onClose: () {},
        ),
        theme: theme(), dir: dir, width: 390, height: 844,
      ));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await _golden(t, 'code_viewer_arabic_$name');
    });

    testWidgets('file tree sticky + search $name', (t) async {
      t.view.physicalSize = const Size(390, 844) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final src = FakeSource();
      for (var i = 0; i < 40; i++) {
        src.fs['$ws/packages/ui/src']!.add(f('packages/ui/src/file_$i.ts', 3));
      }
      final c = FileTreeController(workspacePath: ws, source: src);
      await c.init();
      await c.toggle(c.visibleRows.first);
      await t.pumpWidget(host(
        FileTree(controller: c, strings: _s(dir)),
        theme: theme(), dir: dir, width: 390, height: 844,
      ));
      await t.pumpAndSettle();
      await t.drag(find.byType(ListView), const Offset(0, -150));
      await t.pumpAndSettle();
      await _golden(t, 'tree_sticky_$name');
    });

    testWidgets('file manager wide $name', (t) async {
      t.view.physicalSize = const Size(720, 480) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final c = await buildController();
      await t.pumpWidget(host(
        FileManagerPane(
          controller: c,
          strings: _s(dir),
          source: viewerSourceForFile('$ws/lib/main.dart'),
          content: const ViewerContent.ready(_code),
          onCloseViewer: () {},
        ),
        theme: theme(), dir: dir, width: 720, height: 480,
      ));
      await t.pumpAndSettle();
      await _golden(t, 'file_manager_$name');
    });

    testWidgets('file manager empty + narrow nav-only $name', (t) async {
      t.view.physicalSize = const Size(390, 844) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final c = await buildController();
      await t.pumpWidget(host(
        FileManagerPane(controller: c, strings: _s(dir), mobileOverlay: true),
        theme: theme(), dir: dir, width: 390, height: 844,
      ));
      await t.pumpAndSettle();
      await _golden(t, 'file_manager_narrow_$name');
    });

    testWidgets('directory browser $name', (t) async {
      t.view.physicalSize = const Size(412, 915) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(host(
        Padding(
          padding: const EdgeInsets.all(16),
          child: DirectoryBrowser(service: _GoldenDirs(), strings: _s(dir), initialPath: '/home/u', onSelect: (_) {}, onCancel: () {}),
        ),
        theme: theme(), dir: dir, width: 412, height: 915,
      ));
      await t.pumpAndSettle();
      await _golden(t, 'directory_browser_$name');
    });


    testWidgets('side pane tabs scrolled edge fade $name', (t) async {
      t.view.physicalSize = const Size(390, 844) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final tabs = [
        const SidePaneTab(id: 'fm', type: SidePaneTabType.fileManager, title: ''),
        const SidePaneTab(id: 'cv', type: SidePaneTabType.codeViewer, title: 'WorkspaceFileTree.tsx', sourcePath: '/w/a.tsx'),
        const SidePaneTab(id: 'df', type: SidePaneTabType.diff, title: 'patch.diff'),
        const SidePaneTab(id: 'c2', type: SidePaneTabType.codeViewer, title: 'index.ts', sourcePath: '/w/index.ts'),
      ];
      await t.pumpWidget(host(
        Column(children: [
          SidePaneTabBar(
            tabs: tabs, activeId: 'cv', strings: _s(dir),
            onActivate: (_) {}, onClose: (_) {}, onAdd: () {}, onOverview: () {},
          ),
        ]),
        theme: theme(), dir: dir, scale: 1.0, width: 390, height: 844,
      ));
      await t.pumpAndSettle();
      // Scroll toward the end so both edges can show the fade.
      await t.drag(find.byType(ListView), Offset(dir == TextDirection.rtl ? 120 : -120, 0));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await _golden(t, 'tabs_scrolled_$name');
    });

    for (final scale in [1.0, 2.0]) {
      testWidgets('side pane tabs $name x$scale', (t) async {
        t.view.physicalSize = const Size(430, 932) * 2;
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        final tabs = [
          const SidePaneTab(id: 'fm', type: SidePaneTabType.fileManager, title: ''),
          const SidePaneTab(id: 'cv', type: SidePaneTabType.codeViewer, title: 'WorkspaceFileTree.tsx', sourcePath: '/w/a.tsx'),
          const SidePaneTab(id: 'df', type: SidePaneTabType.diff, title: 'patch.diff'),
        ];
        await t.pumpWidget(host(
          Column(
            children: [
              SidePaneTabBar(
                tabs: tabs, activeId: 'cv', strings: _s(dir),
                onActivate: (_) {}, onClose: (_) {}, onAdd: () {}, onOverview: () {},
              ),
              const SizedBox(height: 12),
              SidePaneTabOverview(
                openTabs: tabs,
                closedTabs: const [SidePaneTab(id: 'old', type: SidePaneTabType.codeViewer, title: 'old.ts', sourcePath: '/w/old.ts')],
                strings: _s(dir), activeId: 'cv',
                onSelectOpen: (_) {}, onReopen: (_) {}, onCloseOpen: (_) {},
              ),
            ],
          ),
          theme: theme(), dir: dir, scale: scale, width: 430, height: 932,
        ));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        await _golden(t, 'tabs_${name}_x$scale');
      });
    }
  }

  testWidgets('code viewer error states rtl', (t) async {
    t.view.physicalSize = const Size(390, 844) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(
      CodeViewerEntry(source: viewerSourceForFile('/w/a.bin'), content: const ViewerContent.binary(), strings: ExplorerStrings.ar, onClose: () {}),
      theme: lightTheme(), dir: TextDirection.rtl, width: 390, height: 844,
    ));
    await t.pumpAndSettle();
    await _golden(t, 'code_viewer_binary_rtl');
  });
}

class _GoldenDirs implements DirectoryService {
  @override
  Future<String> homeDir() async => '/home/u';
  @override
  Future<List<DirEntry>> readDirectory(String path, {bool includeHidden = false}) async => [
    for (final n in ['projects', 'Documents', 'مشاريع', 'node_modules'])
      DirEntry(path: '$path/$n', name: n, type: EntryType.directory),
    DirEntry(path: '$path/shared', name: 'shared', type: EntryType.directory, isSymbolicLink: true),
  ];
}
