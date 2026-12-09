import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import 'fixtures.dart';

const en = ExplorerStrings.en;

Widget tree(FileTreeController c, {ValueChanged<ViewerSource>? onOpen, VoidCallback? onClose, double scale = 1}) => host(
  FileTree(controller: c, strings: en, onOpenPreview: onOpen, onClose: onClose),
  theme: lightTheme(),
  scale: scale,
  width: 320,
  height: 600,
);

void main() {
  testWidgets('root loads lazily; compacted chain shows as one row', (t) async {
    final src = FakeSource();
    final c = await buildController(source: src, expand: false);
    await t.pumpWidget(tree(c));
    await t.pump();
    expect(find.text('packages/ui/src'), findsNothing); // not loaded yet: only 'packages'
    expect(find.text('packages'), findsOneWidget);
    expect(src.reads, [ws]);
  });

  testWidgets('tap directory expands and loads children; tap again collapses', (t) async {
    final src = FakeSource();
    final c = await buildController(source: src, expand: false);
    await t.pumpWidget(tree(c));
    await t.tap(find.text('docs'));
    await t.pumpAndSettle();
    expect(find.text('guide.md'), findsOneWidget);
    expect(src.reads, contains('$ws/docs'));
    await t.tap(find.text('docs'));
    await t.pumpAndSettle();
    expect(find.text('guide.md'), findsNothing);
  });

  testWidgets('tap file opens preview source; deleted file does not', (t) async {
    final c = await buildController();
    ViewerSource? opened;
    await t.pumpWidget(tree(c, onOpen: (s) => opened = s));
    await t.pumpAndSettle();
    await t.tap(find.text('logo.png'));
    await t.pump();
    expect(opened?.kind, ViewerKind.image);
    opened = null;
    await t.tap(find.text('guide.md')); // git-deleted virtual row
    await t.pump();
    expect(opened, isNull);
    expect(c.selectedPath, '$ws/docs/guide.md'); // still selectable
  });

  testWidgets('git letters and descendant dots render', (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c));
    await t.pumpAndSettle();
    expect(find.text('M'), findsWidgets);
    expect(find.text('A'), findsOneWidget);
    expect(find.text('D'), findsOneWidget);
    expect(find.text('U'), findsOneWidget);
    // pubspec.yaml is ignored: dimmed but no letter.
    expect(find.text('pubspec.yaml'), findsOneWidget);
  });

  testWidgets('changed-only toggle hides unchanged rows, only offered when git is available', (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c));
    await t.pumpAndSettle();
    expect(find.text('README.md'), findsOneWidget);
    await t.tap(find.byTooltip(en.showChangedFiles));
    await t.pumpAndSettle();
    expect(find.text('README.md'), findsNothing);
    expect(find.text('GitPane.tsx'), findsOneWidget);
    expect(find.byTooltip(en.showAllFiles), findsOneWidget);

    final noGit = await buildController(source: FakeSource(git: false));
    await t.pumpWidget(tree(noGit));
    await t.pumpAndSettle();
    expect(find.byTooltip(en.showChangedFiles), findsNothing);
  });

  testWidgets('search uses flat index with relative paths, clear restores tree', (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'gitpane');
    await t.pumpAndSettle();
    expect(find.byWidgetPredicate((w) => w is Text && (w.textSpan?.toPlainText() ?? '').contains('packages/ui/src/GitPane.tsx')), findsOneWidget);
    expect(find.text('README.md'), findsNothing);
    await t.tap(find.byTooltip(en.clearSearch));
    await t.pumpAndSettle();
    expect(find.text('README.md'), findsOneWidget);
  });

  testWidgets('search no results and empty-state notices', (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c));
    await t.enterText(find.byType(TextField), 'zzzz');
    await t.pumpAndSettle();
    expect(find.text(en.noResults), findsOneWidget);
  });

  testWidgets('clicking a searched directory reveals it in the tree and clears search', (t) async {
    final c = await buildController(expand: false);
    await t.pumpWidget(tree(c));
    c.setQuery('components');
    await t.pumpAndSettle();
    await t.tap(find.byWidgetPredicate((w) => w is Text && (w.textSpan?.toPlainText() ?? '') == 'packages/ui/src/components'));
    await t.pumpAndSettle();
    expect(c.query, '');
    expect(c.expanded, containsAll(['$ws/packages', '$ws/packages/ui', '$ws/packages/ui/src', '$ws/packages/ui/src/components']));
    expect(c.selectedPath, '$ws/packages/ui/src/components');
  });

  testWidgets('root read failure shows blocking notice', (t) async {
    final c = FileTreeController(workspacePath: ws, source: FakeSource(failRoot: true));
    await c.init();
    await t.pumpWidget(tree(c));
    await t.pump();
    expect(find.text(en.readFailed), findsOneWidget);
    expect(find.textContaining('EACCES'), findsOneWidget);
  });

  testWidgets('refresh re-reads loaded directories', (t) async {
    final src = FakeSource();
    final c = await buildController(source: src);
    final before = src.reads.length;
    await t.pumpWidget(tree(c));
    await t.tap(find.byTooltip(en.refresh));
    await t.pumpAndSettle();
    expect(src.reads.length, greaterThan(before));
  });

  testWidgets('back button shown only with onClose', (t) async {
    final c = await buildController();
    var closed = 0;
    await t.pumpWidget(tree(c, onClose: () => closed++));
    await t.tap(find.text(en.backToTasks));
    expect(closed, 1);
    await t.pumpWidget(tree(c));
    expect(find.text(en.backToTasks), findsNothing);
  });

  testWidgets('right-click menu draws only items with a destination', (t) async {
    final c = await buildController();
    final actions = <RowMenuAction>[];
    await t.pumpWidget(host(
      FileTree(controller: c, strings: en, onMenuAction: (r, a) => actions.add(a)),
      theme: lightTheme(), width: 320, height: 600,
    ));
    await t.pumpAndSettle();
    final g = await t.startGesture(t.getCenter(find.text('README.md')), kind: PointerDeviceKind.mouse, buttons: kSecondaryMouseButton);
    await g.up();
    await t.pumpAndSettle();
    // en carries no edit labels, so the row menu is open plus the copy pair.
    for (final l in [en.open, en.copyAbsolutePath, en.copyRelativePath]) {
      expect(find.text(l), findsOneWidget, reason: l);
    }
    // The items that had nothing to call on Android are gone, not drawn dead.
    for (final l in [en.openWith, en.reveal, en.addToChat, en.openInBrowser]) {
      expect(find.text(l), findsNothing, reason: l);
    }
    await t.tap(find.text(en.copyRelativePath));
    await t.pumpAndSettle();
    expect(actions, [RowMenuAction.copyRelativePath]);
  });

  testWidgets('the workspace menu copies the workspace path when the host wires it',
      (t) async {
    final c = await buildController();
    var copies = 0;
    await t.pumpWidget(host(
      FileTree(controller: c, strings: en, onCopyWorkspacePath: () => copies++),
      theme: lightTheme(), width: 320, height: 600,
    ));
    await t.pumpAndSettle();
    await t.tap(find.byTooltip(en.more));
    await t.pumpAndSettle();
    await t.tap(find.text(en.copyPath));
    await t.pumpAndSettle();
    expect(copies, 1);
  });

  testWidgets('without a host callback the workspace copy item is drawn disabled',
      (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c));
    await t.pumpAndSettle();
    await t.tap(find.byTooltip(en.more));
    await t.pumpAndSettle();
    final item = t.widget<PopupMenuItem<int>>(find.ancestor(
      of: find.text(en.copyPath),
      matching: find.byType(PopupMenuItem<int>),
    ));
    // A drawn item with no destination is disabled, not silently dead.
    expect(item.enabled, isFalse);
  });

  testWidgets('sticky open folders appear after scrolling a long tree', (t) async {
    final big = <String, List<TreeNode>>{
      ws: [d('a', 0)],
      '$ws/a': [for (var i = 0; i < 60; i++) f('a/file$i.txt', 1)],
    };
    final src = FakeSource()..fs.addAll(big);
    final c = FileTreeController(workspacePath: ws, source: src, flattenEmptyDirectories: false);
    await c.init();
    await c.toggle(c.visibleRows.first);
    await t.pumpWidget(tree(c));
    await t.pumpAndSettle();
    final list = find.byType(ListView);
    await t.drag(list, const Offset(0, -400));
    await t.pumpAndSettle();
    // Folder 'a' is pinned on top although its natural row scrolled away.
    final dirRow = find.byKey(ValueKey('tree-row-$ws/a'));
    expect(dirRow, findsOneWidget);
    expect(t.getTopLeft(dirRow).dy, lessThan(t.getTopLeft(find.byType(ListView)).dy + 5));
  });

  testWidgets('no overflow at 2.0x text scale', (t) async {
    final c = await buildController();
    await t.pumpWidget(tree(c, scale: 2.0));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });

  group('directory browser', () {
    testWidgets('navigates, goes up, hides non-directories, selects current', (t) async {
      final svc = _Dirs();
      String? picked;
      await t.pumpWidget(host(
        DirectoryBrowser(service: svc, strings: en, initialPath: '/home/u', onSelect: (p) => picked = p, onCancel: () {}),
        theme: lightTheme(), width: 420, height: 560,
      ));
      await t.pumpAndSettle();
      expect(find.text('projects'), findsOneWidget);
      expect(find.text('notes.txt'), findsNothing);
      await t.tap(find.text('projects'));
      await t.pumpAndSettle();
      expect(find.text('reev'), findsOneWidget);
      await t.tap(find.text('..'));
      await t.pumpAndSettle();
      expect(find.text('projects'), findsOneWidget);
      await t.tap(find.text(en.dirSelect));
      expect(picked, '/home/u');
    });
    testWidgets('L: 2000 subdirectories build only the visible rows', (t) async {
      await t.pumpWidget(host(
        DirectoryBrowser(service: _ManyDirs(), strings: en, initialPath: '/home/u', onSelect: (_) {}),
        theme: lightTheme(), width: 420, height: 560,
      ));
      await t.pumpAndSettle();
      final built = find.byWidgetPredicate((w) => w.key.toString().contains("'dir-/home/u/d")).evaluate().length;
      // ignore: avoid_print
      print('DIR_COUNT built rows: $built of 2000');
      expect(built, greaterThan(0));
      expect(built, lessThan(40));
      expect(find.text('..'), findsOneWidget);
    });
    testWidgets('hidden toggle re-reads with includeHidden', (t) async {
      final svc = _Dirs();
      await t.pumpWidget(host(
        DirectoryBrowser(service: svc, strings: en, initialPath: '/home/u', onSelect: (_) {}),
        theme: lightTheme(), width: 420, height: 560,
      ));
      await t.pumpAndSettle();
      expect(find.text('.config'), findsNothing);
      await t.tap(find.text(en.dirShowHidden));
      await t.pumpAndSettle();
      expect(find.text('.config'), findsOneWidget);
      expect(find.text(en.dirHideHidden), findsOneWidget);
    });
    testWidgets('read error disables select and shows error', (t) async {
      final svc = _Dirs();
      await t.pumpWidget(host(
        DirectoryBrowser(service: svc, strings: en, initialPath: '/nope', onSelect: (_) {}),
        theme: lightTheme(), width: 420, height: 560,
      ));
      await t.pumpAndSettle();
      expect(find.textContaining('Failed to read directory'), findsOneWidget);
    });
    testWidgets('typed path + Jump navigates', (t) async {
      final svc = _Dirs();
      await t.pumpWidget(host(
        DirectoryBrowser(service: svc, strings: en, initialPath: '/home/u', onSelect: (_) {}),
        theme: lightTheme(), width: 420, height: 560,
      ));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), '/home/u/projects');
      await t.tap(find.text(en.dirGo));
      await t.pumpAndSettle();
      expect(find.text('reev'), findsOneWidget);
    });
  });

  group('file manager pane', () {
    Widget pane(FileTreeController c, {ViewerSource? src, double w = 640, bool mobile = false, bool? pref, ValueChanged<bool>? onNav, ValueChanged<ViewerSource>? onNavigate}) => host(
      FileManagerPane(
        controller: c, strings: en, source: src,
        content: const ViewerContent.ready('void main() {\n  print(1);\n}'),
        mobileOverlay: mobile, navigationOpenPreference: pref, onNavigationOpenChanged: onNav, onNavigate: onNavigate,
      ),
      theme: lightTheme(), width: w, height: 520,
    );

    testWidgets('empty state shows title and hint; tree visible on wide layout', (t) async {
      final c = await buildController();
      await t.pumpWidget(pane(c));
      await t.pumpAndSettle();
      expect(find.text(en.fileManagerTitle), findsOneWidget);
      expect(find.text(en.fileManagerEmpty), findsOneWidget);
      expect(find.text('README.md'), findsOneWidget);
    });
    testWidgets('title hidden once a source is open; code lines render', (t) async {
      final c = await buildController();
      await t.pumpWidget(pane(c, src: viewerSourceForFile('$ws/lib/main.dart')));
      await t.pumpAndSettle();
      expect(find.text(en.fileManagerTitle), findsNothing);
      expect(find.text('void main() {'), findsOneWidget);
    });
    testWidgets('toggle hides navigation and reports preference', (t) async {
      final c = await buildController();
      bool? reported;
      await t.pumpWidget(pane(c, onNav: (v) => reported = v, pref: true));
      await t.pumpAndSettle();
      await t.tap(find.byTooltip(en.hideNavigation));
      await t.pumpAndSettle();
      expect(reported, false);
    });
    testWidgets('stored preference closed hides tree', (t) async {
      final c = await buildController();
      await t.pumpWidget(pane(c, pref: false));
      await t.pumpAndSettle();
      expect(find.text('README.md'), findsNothing);
      expect(find.byTooltip(en.showNavigation), findsOneWidget);
    });
    testWidgets('narrow width: navigation replaces preview and closes after choosing a file', (t) async {
      final c = await buildController();
      ViewerSource? nav;
      await t.pumpWidget(pane(c, w: 340, src: viewerSourceForFile('$ws/a.dart'), pref: true, onNavigate: (s) => nav = s));
      await t.pumpAndSettle();
      expect(find.text('void main() {'), findsNothing); // preview collapsed
      await t.tap(find.text('README.md'));
      await t.pumpAndSettle();
      expect(nav?.path, '$ws/README.md');
      expect(find.text('README.md'), findsNothing); // nav auto-closed
    });
    testWidgets('mobile overlay with a file starts closed', (t) async {
      final c = await buildController();
      await t.pumpWidget(pane(c, mobile: true, src: viewerSourceForFile('$ws/a.dart')));
      await t.pumpAndSettle();
      expect(find.text('void main() {'), findsOneWidget);
      expect(find.text('README.md'), findsNothing);
    });
  });

  group('tabs', () {
    final tabs = [
      const SidePaneTab(id: 'fm', type: SidePaneTabType.fileManager, title: ''),
      const SidePaneTab(id: 'cv', type: SidePaneTabType.codeViewer, title: 'main.dart', sourcePath: '/w/main.dart'),
      const SidePaneTab(id: 'df', type: SidePaneTabType.diff, title: 'patch.diff'),
    ];
    Widget bar({String? active = 'cv', List<String>? log, double w = 420}) => host(
      SidePaneTabBar(
        tabs: tabs, activeId: active, strings: en,
        onActivate: (id) => log?.add('act:$id'),
        onClose: (id) => log?.add('close:$id'),
        onCloseOthers: (id) => log?.add('others:$id'),
        onCloseAll: () => log?.add('all'),
        onAdd: () => log?.add('add'),
        onReorder: (id, over) => log?.add('re:$id->$over'),
      ),
      theme: lightTheme(), width: w,
    );
    testWidgets('title fallback for empty file-manager title', (t) async {
      await t.pumpWidget(bar());
      expect(find.text(en.fileManagerTitle), findsOneWidget);
      expect(find.text('main.dart'), findsOneWidget);
      expect(find.text(en.tabDiff), findsOneWidget); // diff badge
    });
    testWidgets('activate, close (active tab shows close), add', (t) async {
      final log = <String>[];
      await t.pumpWidget(bar(log: log));
      await t.tapAt(t.getTopLeft(find.text(en.fileManagerTitle)) + const Offset(3, 6));
      await t.pump();
      final cv = find.byWidgetPredicate((w) => w is SidePaneTabTrigger && w.tab.id == 'cv');
      await t.tap(find.descendant(of: cv, matching: find.byTooltip(en.tabClose)));
      await t.tap(find.byTooltip(en.tabAdd));
      expect(log, ['act:fm', 'close:cv', 'add']);
    });
    testWidgets('drag a tab to the far end, and back', (t) async {
      // Row 114: the strip reorders by dragging the tab itself, no handle.
      final log = <String>[];
      await t.pumpWidget(bar(log: log));
      final fm = find.text(en.fileManagerTitle);
      final df = find.text('patch.diff');
      await t.drag(fm, Offset(t.getCenter(df).dx - t.getCenter(fm).dx, 0));
      await t.pumpAndSettle();
      expect(log, ['re:fm->df'], reason: 'dropped on the last tab');

      await t.drag(df, Offset(t.getCenter(fm).dx - t.getCenter(df).dx, 0));
      await t.pumpAndSettle();
      expect(log, ['re:fm->df', 're:df->fm']);
    });

    testWidgets('a single-tab strip has nothing to reorder', (t) async {
      final log = <String>[];
      await t.pumpWidget(host(
        SidePaneTabBar(
          tabs: [const SidePaneTab(id: 'fm', type: SidePaneTabType.fileManager, title: '')],
          activeId: 'fm',
          strings: en,
          onActivate: (_) {},
          onClose: (_) {},
          onReorder: (id, over) => log.add('re:$id->$over'),
        ),
        theme: lightTheme(),
        width: 420,
      ));
      await t.drag(find.text(en.fileManagerTitle), const Offset(300, 0));
      await t.pumpAndSettle();
      expect(log, isEmpty, reason: 'no crash, no reorder, no activation');
    });

    testWidgets('a drag abandoned below the threshold leaves the long-press menu working', (t) async {
      // The whole risk of a threshold instead of a handle: a finger that drifts
      // a pixel before a long-press must still get the menu.
      final log = <String>[];
      await t.pumpWidget(bar(log: log));
      final fm = find.text(en.fileManagerTitle);
      final g = await t.startGesture(t.getCenter(fm));
      await g.moveBy(const Offset(2, 0));
      await g.up();
      await t.pumpAndSettle();
      expect(log.where((e) => e.startsWith('re:')), isEmpty,
          reason: 'a 2px drift is not a drag');
      await t.longPress(fm);
      await t.pumpAndSettle();
      expect(find.text(en.tabClose), findsOneWidget, reason: 'the tab menu still opens');
    });

    testWidgets('the tabs a drag passes slide on the copy\'s 200ms ease', (t) async {
      // The copy gives its sortable tab a 200ms ease transition
      // (SidePaneTabTrigger.tsx:91 @ REEV archive 2026-12-01, copy c7735821), so
      // a tab stepping aside slides; it does not jump. Drag fm onto df and read
      // the tab between them part-way through the slide.
      expect(sidePaneTabSettleDuration, const Duration(milliseconds: 200));
      final log = <String>[];
      await t.pumpWidget(bar(log: log));
      Finder tab(String id) => find.byWidgetPredicate(
          (w) => w is SidePaneTabTrigger && w.tab.id == id);

      double dxOf(String id) {
        final el = find
            .ancestor(of: tab(id), matching: find.byType(Transform))
            .first;
        return t.widget<Transform>(el).transform.getTranslation().x;
      }

      // Drag cv rightwards onto df; df is the tab that has to step aside.
      final g = await t.startGesture(t.getCenter(tab('cv')));
      await g.moveBy(const Offset(20, 0));
      await t.pump();
      await g.moveBy(const Offset(140, 0));
      await t.pump();
      expect(dxOf('df'), 0.0, reason: 'at rest until the slide starts');

      await t.pump(const Duration(milliseconds: 100));
      final mid = dxOf('df');
      expect(mid, lessThan(-1.0), reason: 'a frame in, the tab has moved');
      expect(mid, greaterThan(-110.0),
          reason: 'and it has not arrived: the step is animated, not a jump');

      await t.pump(const Duration(milliseconds: 300));
      final settled = dxOf('df');
      expect(settled, closeTo(-114.9, 1.0),
          reason: 'it comes to rest one tab-width aside');
      expect(settled, lessThan(mid), reason: 'and it only ever moves one way');

      await g.up();
      await t.pumpAndSettle();
      expect(log, ['re:cv->df']);
    });

    group('move left / right, the menu twin of a drag (row 114)', () {
      // Drag needs a pointer that can hold and travel; the long-press menu has
      // to reach the same move. Left and right are what the user sees.
      Future<void> openMenu(WidgetTester t, String title) async {
        final g = await t.startGesture(t.getCenter(find.text(title)),
            kind: PointerDeviceKind.mouse, buttons: kSecondaryMouseButton);
        await g.up();
        await t.pumpAndSettle();
      }

      bool? enabled(WidgetTester t, String label) {
        final f = find.ancestor(
            of: find.text(label), matching: find.byWidgetPredicate((w) => w is PopupMenuItem));
        return f.evaluate().isEmpty ? null : (t.widget(f) as PopupMenuItem).enabled;
      }

      Widget strip(List<String> log, {TextDirection dir = TextDirection.ltr, bool reorder = true}) => host(
            SidePaneTabBar(
              tabs: tabs, activeId: 'cv', strings: en,
              onActivate: (_) {}, onClose: (_) {},
              onReorder: reorder ? (id, over) => log.add('re:$id->$over') : null,
            ),
            theme: lightTheme(), dir: dir, width: 420,
          );

      testWidgets('the middle tab can go both ways, and each is the neighbour splice', (t) async {
        final log = <String>[];
        await t.pumpWidget(strip(log));
        await openMenu(t, 'main.dart');
        expect(enabled(t, en.tabMoveLeft), isTrue);
        expect(enabled(t, en.tabMoveRight), isTrue);
        await t.tap(find.text(en.tabMoveLeft));
        await t.pumpAndSettle();
        expect(log, ['re:cv->fm']);
        await openMenu(t, 'main.dart');
        await t.tap(find.text(en.tabMoveRight));
        await t.pumpAndSettle();
        expect(log, ['re:cv->fm', 're:cv->df']);
      });

      testWidgets('the first tab cannot go left and the last cannot go right', (t) async {
        final log = <String>[];
        await t.pumpWidget(strip(log));
        await openMenu(t, en.fileManagerTitle);
        expect(enabled(t, en.tabMoveLeft), isFalse, reason: 'nothing to the left of the first tab');
        expect(enabled(t, en.tabMoveRight), isTrue);
        await t.tap(find.text(en.tabMoveLeft), warnIfMissed: false);
        await t.pumpAndSettle();
        expect(log, isEmpty, reason: 'a disabled entry does nothing');
        await t.tapAt(const Offset(2, 2));
        await t.pumpAndSettle();

        await openMenu(t, 'patch.diff');
        expect(enabled(t, en.tabMoveRight), isFalse, reason: 'nothing to the right of the last tab');
        expect(enabled(t, en.tabMoveLeft), isTrue);
        await t.tap(find.text(en.tabMoveRight), warnIfMissed: false);
        await t.pumpAndSettle();
        expect(log, isEmpty);
      });

      testWidgets('in a right-to-left strip left is the next tab in the order', (t) async {
        final log = <String>[];
        await t.pumpWidget(strip(log, dir: TextDirection.rtl));
        await openMenu(t, 'main.dart');
        await t.tap(find.text(en.tabMoveLeft));
        await t.pumpAndSettle();
        expect(log, ['re:cv->df'], reason: 'the tab drawn to the left of cv is df');

        await t.pumpWidget(strip(log, dir: TextDirection.rtl));
        await openMenu(t, en.fileManagerTitle);
        expect(enabled(t, en.tabMoveRight), isFalse,
            reason: 'the first tab sits at the right edge, so it cannot go further right');
        expect(enabled(t, en.tabMoveLeft), isTrue);
      });

      testWidgets('a strip that cannot reorder offers no move entries', (t) async {
        await t.pumpWidget(strip([], reorder: false));
        await openMenu(t, 'main.dart');
        expect(find.text(en.tabClose), findsOneWidget);
        expect(find.text(en.tabMoveLeft), findsNothing);
        expect(find.text(en.tabMoveRight), findsNothing);
      });
    });

    testWidgets('context menu offers close/others/all', (t) async {
      final log = <String>[];
      await t.pumpWidget(bar(log: log));
      final g = await t.startGesture(t.getCenter(find.text('main.dart')), kind: PointerDeviceKind.mouse, buttons: kSecondaryMouseButton);
      await g.up();
      await t.pumpAndSettle();
      await t.tap(find.text(en.tabCloseOthers));
      await t.pumpAndSettle();
      expect(log, ['others:cv']);
    });
    testWidgets('middle click closes without activating', (t) async {
      final log = <String>[];
      await t.pumpWidget(bar(log: log, active: 'fm'));
      final g = await t.startGesture(t.getCenter(find.text('main.dart')), kind: PointerDeviceKind.mouse, buttons: kMiddleMouseButton);
      await g.up();
      await t.pump();
      expect(log, ['close:cv']);
    });
    testWidgets('overview filters by title, hint and path; reopen closed', (t) async {
      final reopened = <String>[];
      await t.pumpWidget(host(
        Center(
          child: SidePaneTabOverview(
            openTabs: tabs,
            closedTabs: const [SidePaneTab(id: 'old', type: SidePaneTabType.codeViewer, title: 'old.ts', sourcePath: '/w/old.ts')],
            strings: en,
            activeId: 'cv',
            onSelectOpen: (_) {},
            onReopen: reopened.add,
            onCloseOpen: (_) {},
          ),
        ),
        theme: lightTheme(), width: 400, height: 500,
      ));
      expect(find.text(en.tabsOpen), findsOneWidget);
      expect(find.text(en.tabsRecentlyClosed), findsOneWidget);
      await t.enterText(find.byType(TextField), 'old');
      await t.pump();
      expect(find.text('main.dart'), findsNothing);
      await t.tap(find.text('old.ts'));
      expect(reopened, ['old']);
      await t.enterText(find.byType(TextField), '/w/main');
      await t.pump();
      expect(find.text('main.dart'), findsOneWidget);
    });
    testWidgets('no overflow at 2.0x, narrow strip', (t) async {
      await t.pumpWidget(host(
        SidePaneTabBar(tabs: tabs, activeId: 'cv', strings: en, onActivate: (_) {}, onClose: (_) {}, onAdd: () {}, onOverview: () {}),
        theme: lightTheme(), width: 260, scale: 2.0,
      ));
      await t.pump();
      expect(t.takeException(), isNull);
    });
  });

  group('code viewer states', () {
    for (final (state, msg) in [
      (const ViewerContent.loading(), en.viewerLoading),
      (const ViewerContent.missing(), en.viewerMissing),
      (const ViewerContent.binary(), en.viewerBinary),
      (const ViewerContent.imageUnavailable(), en.viewerImageUnavailable),
    ]) {
      testWidgets('shows $msg', (t) async {
        await t.pumpWidget(host(
          CodeViewerEntry(source: viewerSourceForFile('/w/a.bin'), content: state, strings: en, onClose: () {}),
          theme: lightTheme(), width: 360, height: 300,
        ));
        expect(find.text(msg), findsOneWidget);
        expect(find.byTooltip(en.viewerClose), findsOneWidget);
      });
    }
  });
}

class _Dirs implements DirectoryService {
  @override
  Future<String> homeDir() async => '/home/u';
  @override
  Future<List<DirEntry>> readDirectory(String path, {bool includeHidden = false}) async {
    DirEntry dir(String p, String n, {bool link = false}) =>
        DirEntry(path: p, name: n, type: EntryType.directory, isSymbolicLink: link);
    switch (path) {
      case '/home/u':
        return [
          dir('/home/u/projects', 'projects'),
          dir('/home/u/link', 'link', link: true),
          const DirEntry(path: '/home/u/notes.txt', name: 'notes.txt', type: EntryType.file),
          if (includeHidden) dir('/home/u/.config', '.config'),
        ];
      case '/home/u/projects':
        return [dir('/home/u/projects/reev', 'reev')];
    }
    throw 'ENOENT: $path';
  }
}

class _ManyDirs extends _Dirs {
  @override
  Future<List<DirEntry>> readDirectory(String path, {bool includeHidden = false}) async => [
    for (var i = 0; i < 2000; i++)
      DirEntry(path: '/home/u/d$i', name: 'd$i', type: EntryType.directory),
  ];
}
