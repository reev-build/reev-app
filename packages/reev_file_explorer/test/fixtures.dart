import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

const ws = '/home/u/reev';

TreeNode d(String p, int depth) =>
    TreeNode(path: '$ws/$p', name: p.split('/').last, type: EntryType.directory, depth: depth);
TreeNode f(String p, int depth) =>
    TreeNode(path: '$ws/$p', name: p.split('/').last, type: EntryType.file, depth: depth);

class FakeSource implements FileTreeDataSource {
  FakeSource({this.git = true, this.failRoot = false});
  final bool git;
  final bool failRoot;
  final reads = <String>[];
  final Map<String, List<TreeNode>> fs = {
    ws: [d('packages', 0), d('docs', 0), f('README.md', 0), f('ملاحظات المشروع.md', 0), f('pubspec.yaml', 0)],
    '$ws/packages': [d('packages/ui', 1)],
    '$ws/packages/ui': [d('packages/ui/src', 2)],
    '$ws/packages/ui/src': [
      d('packages/ui/src/components', 3),
      f('packages/ui/src/GitPane.tsx', 3),
      f('packages/ui/src/WorkspaceFileTree.tsx', 3),
      f('packages/ui/src/index.ts', 3),
    ],
    '$ws/packages/ui/src/components': [f('packages/ui/src/components/button.tsx', 4)],
    '$ws/docs': [f('docs/guide.md', 1), f('docs/logo.png', 1)],
  };
  @override
  Future<List<TreeNode>> readDirectory(String path, int childDepth) async {
    reads.add(path);
    if (failRoot && path == ws) throw 'EACCES: permission denied';
    return fs[path] ?? [];
  }

  @override
  Future<GitSnapshot> gitStatus() async => GitSnapshot(
    available: git,
    changes: [
      GitChange(path: '$ws/packages/ui/src/GitPane.tsx', kind: GitStatus.modified),
      GitChange(path: '$ws/packages/ui/src/index.ts', kind: GitStatus.added),
      GitChange(path: '$ws/docs/guide.md', kind: GitStatus.deleted),
      GitChange(path: '$ws/docs/logo.png', kind: GitStatus.modified, isUntracked: true),
    ],
    ignoredPaths: ['$ws/pubspec.yaml'],
  );
}

Future<List<SearchEntry>> fakeIndex() async => [
  SearchEntry(path: '$ws/README.md', relativePath: 'README.md', type: EntryType.file),
  SearchEntry(path: '$ws/packages/ui/src/GitPane.tsx', relativePath: 'packages/ui/src/GitPane.tsx', type: EntryType.file),
  SearchEntry(path: '$ws/packages/ui/src/components', relativePath: 'packages/ui/src/components', type: EntryType.directory),
];

Future<FileTreeController> buildController({FakeSource? source, bool expand = true}) async {
  final c = FileTreeController(workspacePath: ws, source: source ?? FakeSource(), searchIndex: fakeIndex);
  await c.init();
  if (expand) {
    await c.toggle(c.visibleRows.firstWhere((r) => r.name == 'packages'));
    await c.toggle(c.visibleRows.firstWhere((r) => r.name == 'docs'));
  }
  return c;
}

Widget host(Widget child, {required ThemeData theme, TextDirection dir = TextDirection.ltr, double scale = 1.0, double? width, double? height}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: theme,
    builder: (context, c) => MediaQuery(
      data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(scale)),
      child: Directionality(textDirection: dir, child: c!),
    ),
    home: Scaffold(
      backgroundColor: theme.scaffoldBackgroundColor,
      body: Align(
        alignment: Alignment.topCenter,
        child: SizedBox(width: width, height: height, child: child),
      ),
    ),
  );
}

ThemeData lightTheme() => ReevTheme.zaiLight();
ThemeData darkTheme() => ReevTheme.zaiDark();
