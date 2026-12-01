import 'package:flutter_test/flutter_test.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import 'fixtures.dart';

void main() {
  group('git status', () {
    test('keeps higher-priority status when staged+unstaged both exist', () {
      final m = buildGitStatusByPath([
        const GitChange(path: '/a/x', kind: GitStatus.modified),
        const GitChange(path: '/a/x', kind: GitStatus.added),
        const GitChange(path: '/a/x', kind: GitStatus.modified),
      ]);
      expect(m['/a/x'], GitStatus.added);
    });
    test('untracked section/flag wins over kind', () {
      final m = buildGitStatusByPath([
        const GitChange(path: '/a/y', kind: GitStatus.added, section: 'untracked'),
      ]);
      expect(m['/a/y'], GitStatus.untracked);
    });
    test('normalizes backslashes and trailing slashes', () {
      final m = buildGitStatusByPath([const GitChange(path: r'C:\w\a\', kind: GitStatus.modified)]);
      expect(gitStatusFor(m, 'C:/w/a'), GitStatus.modified);
    });
    test('directory dot priority: modified over added/deleted/untracked (ignored map value sorts first, as in the original comparator)', () {
      final m = {
        '/w/d/a': GitStatus.untracked,
        '/w/d/b': GitStatus.modified,
        '/w/d/c': GitStatus.ignored,
      };
      expect(directoryGitStatuses({'/w/d/a': GitStatus.untracked, '/w/d/b': GitStatus.modified}, '/w/d'),
          [GitStatus.modified, GitStatus.untracked]);
      expect(directoryGitStatuses(m, '/w/d'), [GitStatus.ignored, GitStatus.modified, GitStatus.untracked]);
    });
    test('row display status: own wins, else first descendant', () {
      expect(rowDisplayGitStatus(null, [GitStatus.modified]), GitStatus.modified);
      expect(rowDisplayGitStatus(GitStatus.added, [GitStatus.modified]), GitStatus.added);
      expect(rowDisplayGitStatus(null, []), isNull);
    });
    test('indicator letters, ignored has none', () {
      expect(gitStatusIndicator(GitStatus.untracked), 'U');
      expect(gitStatusIndicator(GitStatus.renamed), 'R');
      expect(gitStatusIndicator(GitStatus.ignored), isNull);
    });
    test('git availability needs executable and repository', () {
      expect(isGitStatusAvailable(isGitAvailable: true, isRepository: false), isFalse);
      expect(isGitStatusAvailable(isGitAvailable: true, isRepository: true), isTrue);
    });
    test('deleted virtual file rows are added in sorted position', () {
      final out = addDeletedGitRows(
        rootPath: ws,
        childrenByDirectory: {ws: [d('docs', 0), f('b.txt', 0)]},
        statusByPath: {'$ws/a.txt': GitStatus.deleted},
      );
      expect(out[ws]!.map((n) => n.name), ['docs', 'a.txt', 'b.txt']);
    });
    test('deleted row only added once and only for loaded parents', () {
      final input = {ws: [f('a.txt', 0)]};
      final out = addDeletedGitRows(
        rootPath: ws,
        childrenByDirectory: input,
        statusByPath: {'$ws/a.txt': GitStatus.deleted, '$ws/unloaded/z.txt': GitStatus.deleted},
      );
      expect(out[ws]!.length, 1);
      expect(identical(out, input), isTrue);
    });
  });

  group('paths', () {
    test('relative path', () {
      expect(relativePath('/w', '/w/a/b.txt'), 'b.txt'.isEmpty ? '' : 'a/b.txt');
      expect(relativePath('/w', '/w'), '.');
      expect(relativePath('/w', '/other/x.txt'), 'x.txt');
    });
    test('ancestors and depth', () {
      expect(ancestorDirectories('/w', '/w/a/b/c.txt'), ['/w/a', '/w/a/b']);
      expect(ancestorDirectories('/w', '/w/c.txt'), isEmpty);
      expect(directoryChildDepth('/w', '/w/a/b'), 2);
      expect(directoryChildDepth('/w', '/w'), 0);
    });
    test('windows separator preserved', () {
      expect(ancestorDirectories(r'C:\w', r'C:\w\a\b.txt'), [r'C:\w\a']);
      expect(parentDirectory(r'C:\w', r'C:\w\a\b'), r'C:\w\a');
    });
    test('parent directory', () {
      expect(parentDirectory('/w', '/w/a'), '/w');
      expect(parentDirectory('/w', '/w/a/b'), '/w/a');
      expect(parentDirectory('/w', '/w'), isNull);
    });
    test('search reveal paths', () {
      expect(searchDirectoryRevealPaths(workspacePath: '/w', directoryPath: '/w/a/b'), ['/w/a', '/w/a/b']);
      expect(searchDirectoryRevealPaths(workspacePath: '/w', directoryPath: '/x/a'), isEmpty);
    });
  });

  group('flatten', () {
    final kids = <String, List<TreeNode>>{
      ws: [d('packages', 0)],
      '$ws/packages': [d('packages/ui', 1)],
      '$ws/packages/ui': [d('packages/ui/src', 2)],
      '$ws/packages/ui/src': [f('packages/ui/src/a.ts', 3), f('packages/ui/src/b.ts', 3)],
    };
    test('compacts single-child directory chains into a/b/c row', () {
      final rows = flattenTreeRows(
        rootPath: ws,
        childrenByDirectory: kids,
        expandedPaths: {'$ws/packages/ui/src'},
        loadedDirectoryPaths: {ws, '$ws/packages', '$ws/packages/ui', '$ws/packages/ui/src'},
        flattenEmptyDirectories: true,
      );
      expect(rows.map((r) => r.name), ['packages/ui/src', 'a.ts', 'b.ts']);
      expect(rows.first.compactedPaths!.length, 3);
      expect(rows.first.expanded, isTrue);
      // Children keep visual depth 1 (compact offset removed).
      expect(rows[1].depth, 1);
    });
    test('symlink directories never compact', () {
      final k = {
        ws: [TreeNode(path: '$ws/l', name: 'l', type: EntryType.directory, depth: 0, isSymbolicLink: true)],
        '$ws/l': [d('l/l', 1)],
      };
      final rows = flattenTreeRows(
        rootPath: ws,
        childrenByDirectory: k,
        expandedPaths: {},
        loadedDirectoryPaths: {ws, '$ws/l'},
        flattenEmptyDirectories: true,
      );
      expect(rows.single.name, 'l');
    });
    test('no compaction when disabled and carries loading/error flags', () {
      final rows = flattenTreeRows(
        rootPath: ws,
        childrenByDirectory: kids,
        expandedPaths: {},
        loadedDirectoryPaths: {ws},
        loadingDirectoryPaths: {'$ws/packages'},
        errorByDirectory: {'$ws/packages': 'boom'},
      );
      expect(rows.single.loading, isTrue);
      expect(rows.single.error, 'boom');
    });
  });

  group('filter', () {
    final rows = [
      TreeRow(node: d('src', 0), expanded: true),
      TreeRow(node: f('src/a.dart', 1)),
      TreeRow(node: f('src/b.txt', 1)),
      TreeRow(node: d('lib', 0), expanded: true),
      TreeRow(node: f('lib/c.dart', 1)),
    ];
    test('name search keeps matched rows plus ancestor dirs', () {
      final out = filterTreeRows(rows: rows, searchQuery: ' A.DART ', changedOnly: false, statusByPath: {});
      expect(out.map((r) => r.name), ['src', 'a.dart']);
    });
    test('matched directory keeps its descendants', () {
      final out = filterTreeRows(rows: rows, searchQuery: 'lib', changedOnly: false, statusByPath: {});
      expect(out.map((r) => r.name), ['lib', 'c.dart']);
    });
    test('no match gives empty', () {
      expect(filterTreeRows(rows: rows, searchQuery: 'zzz', changedOnly: false, statusByPath: {}), isEmpty);
    });
    test('changed only keeps changed files and dirs with changed descendants, not ignored', () {
      final st = {'$ws/src/a.dart': GitStatus.modified, '$ws/src/b.txt': GitStatus.ignored};
      final r2 = [
        TreeRow(node: d('src', 0), expanded: true),
        TreeRow(node: f('src/a.dart', 1)),
        TreeRow(node: f('src/b.txt', 1)),
      ];
      final out = filterTreeRows(rows: r2, searchQuery: '', changedOnly: true, statusByPath: st);
      expect(out.map((r) => r.name), ['src', 'a.dart']);
    });
  });

  group('sticky folders', () {
    final rows = <TreeRow>[
      TreeRow(node: d('a', 0), expanded: true),
      TreeRow(node: d('a/b', 1), expanded: true),
      for (var i = 0; i < 20; i++) TreeRow(node: f('a/b/f$i', 2)),
      TreeRow(node: f('z', 0)),
    ];
    test('none at top', () {
      expect(stickyFolders(rows: rows, scrollOffset: 0), isEmpty);
    });
    test('stacks open ancestors once scrolled past them', () {
      final s = stickyFolders(rows: rows, scrollOffset: 28 * 5);
      expect(s.map((e) => e.row.name), ['a', 'b']);
      expect(s.map((e) => e.index), [0, 1]);
    });
    test('disabled while searching', () {
      expect(stickyFolders(rows: rows, scrollOffset: 200, enabled: false), isEmpty);
    });
    test('honors scaled row height', () {
      final s = stickyFolders(rows: rows, scrollOffset: 56 * 5, rowHeight: 56);
      expect(s.length, 2);
    });
  });

  group('viewer sources', () {
    test('images become image sources (svg stays a text file)', () {
      expect(viewerSourceForFile('/w/a.PNG').kind, ViewerKind.image);
      expect(viewerSourceForFile('/w/a.png').mediaType, 'image/png');
      expect(viewerSourceForFile('/w/a.svg').kind, ViewerKind.file);
    });
    test('media and plain files', () {
      expect(viewerSourceForFile('/w/a.mp4').kind, ViewerKind.media);
      final s = viewerSourceForFile('/w/dir/main.dart');
      expect(s.kind, ViewerKind.file);
      expect(s.title, 'main.dart');
    });
    test('html detection', () {
      expect(isHtmlFile(TreeRow(node: f('x.HTML', 0))), isTrue);
      expect(isHtmlFile(TreeRow(node: d('x.html', 0))), isFalse);
    });
  });

  test('directory browser entry helpers', () {
    final e = [
      const DirEntry(path: '/a', name: 'a', type: EntryType.directory),
      const DirEntry(path: '/b', name: 'b', type: EntryType.file),
      const DirEntry(path: '/c', name: 'c', type: EntryType.directory, isSymbolicLink: true),
    ];
    expect(filterDirectoryBrowserEntries(e).map((x) => x.name), ['a', 'c']);
    expect(isSymlinkDirectory(e[2]), isTrue);
    expect(isSymlinkDirectory(e[0]), isFalse);
  });
}
