import 'dart:math' as math;

/// Pure model: port of workspace-file-tree/model.ts, searchRows.ts,
/// statusStyles.ts and useWorkspaceFileTreeStickyFolders.ts. No Flutter deps.

enum EntryType { file, directory }

enum GitStatus { modified, added, deleted, renamed, untracked, ignored }

const _filePriority = {
  GitStatus.ignored: 0,
  GitStatus.modified: 1,
  GitStatus.renamed: 2,
  GitStatus.deleted: 3,
  GitStatus.added: 4,
  GitStatus.untracked: 5,
};

// Directory dot priority: VS Code decoration order (modified over A/D/R/U).
const _dirPriority = {
  GitStatus.added: 1,
  GitStatus.deleted: 1,
  GitStatus.renamed: 1,
  GitStatus.untracked: 1,
  GitStatus.modified: 2,
  GitStatus.ignored: 3,
};

/// Single letter shown at the end of a row; ignored has none.
String? gitStatusIndicator(GitStatus s) => switch (s) {
  GitStatus.modified => 'M',
  GitStatus.added => 'A',
  GitStatus.deleted => 'D',
  GitStatus.renamed => 'R',
  GitStatus.untracked => 'U',
  GitStatus.ignored => null,
};

class GitChange {
  const GitChange({
    required this.path,
    required this.kind,
    this.isUntracked = false,
    this.section,
  });
  final String path;
  final GitStatus kind;
  final bool isUntracked;
  final String? section;
}

String normalizePath(String p) => p.replaceAll('\\', '/').replaceAll(RegExp(r'/+$'), '');

String pathLeaf(String p) {
  final n = normalizePath(p);
  final i = n.lastIndexOf('/');
  return i < 0 ? n : n.substring(i + 1);
}

GitStatus _resolve(GitChange c) =>
    (c.isUntracked || c.section == 'untracked') ? GitStatus.untracked : c.kind;

Map<String, GitStatus> buildGitStatusByPath(Iterable<GitChange> changes) {
  final out = <String, GitStatus>{};
  for (final c in changes) {
    final key = normalizePath(c.path);
    final next = _resolve(c);
    final existing = out[key];
    if (existing != null && _filePriority[existing]! >= _filePriority[next]!) {
      continue;
    }
    out[key] = next;
  }
  return out;
}

bool isGitStatusAvailable({required bool isGitAvailable, required bool isRepository}) =>
    isGitAvailable && isRepository;

GitStatus? gitStatusFor(Map<String, GitStatus> m, String path) => m[normalizePath(path)];

bool isDeletedFile(EntryType type, GitStatus? s) => type != EntryType.directory && s == GitStatus.deleted;

/// Directory descendants' statuses, highest dot priority first.
List<GitStatus> directoryGitStatuses(Map<String, GitStatus> m, String dir) {
  final prefix = '${normalizePath(dir)}/';
  final set = <GitStatus>{};
  for (final e in m.entries) {
    if (normalizePath(e.key).startsWith(prefix)) set.add(e.value);
  }
  final l = set.toList()..sort((a, b) => _dirPriority[b]! - _dirPriority[a]!);
  return l;
}

/// Row text/dot status: own status wins, else first descendant status.
GitStatus? rowDisplayGitStatus(GitStatus? own, List<GitStatus> dirStatuses) =>
    own ?? (dirStatuses.isEmpty ? null : dirStatuses.first);

class TreeNode {
  const TreeNode({
    required this.path,
    required this.name,
    required this.type,
    required this.depth,
    this.isSymbolicLink = false,
  });
  final String path;
  final String name;
  final EntryType type;
  final int depth;
  final bool isSymbolicLink;
  TreeNode copyWith({String? name, int? depth}) => TreeNode(
    path: path,
    name: name ?? this.name,
    type: type,
    depth: depth ?? this.depth,
    isSymbolicLink: isSymbolicLink,
  );
}

class TreeRow {
  const TreeRow({
    required this.node,
    this.expanded = false,
    this.loaded = false,
    this.loading = false,
    this.error,
    this.compactedPaths,
  });
  final TreeNode node;
  final bool expanded;
  final bool loaded;
  final bool loading;
  final String? error;
  final List<String>? compactedPaths;
  String get path => node.path;
  String get name => node.name;
  EntryType get type => node.type;
  int get depth => node.depth;
  bool get isDirectory => node.type == EntryType.directory;
}

String relativePath(String workspace, String file) {
  final w = normalizePath(workspace);
  final f = normalizePath(file);
  if (w == f) return '.';
  if (f.startsWith('$w/')) return f.substring(w.length + 1);
  return pathLeaf(file);
}

bool pathsEqual(String a, String b) => normalizePath(a) == normalizePath(b);

bool isPathInside(String workspace, String file) {
  final w = normalizePath(workspace);
  final f = normalizePath(file);
  return f == w || f.startsWith('$w/');
}

List<String> ancestorDirectories(String workspace, String file) {
  final w = normalizePath(workspace);
  final f = normalizePath(file);
  if (!isPathInside(workspace, file) || f == w) return [];
  final segs = f.substring(w.length + 1).split('/').where((s) => s.isNotEmpty).toList();
  if (segs.length <= 1) return [];
  final sep = file.contains('\\') && !file.contains('/') ? '\\' : '/';
  var cur = workspace.replaceAll(RegExp(r'[\\/]+$'), '');
  final out = <String>[];
  for (final s in segs.sublist(0, segs.length - 1)) {
    cur = '$cur$sep$s';
    out.add(cur);
  }
  return out;
}

int directoryChildDepth(String workspace, String dir) {
  final w = normalizePath(workspace);
  final d = normalizePath(dir);
  if (d == w || !isPathInside(workspace, dir)) return 0;
  return d.substring(w.length + 1).split('/').where((s) => s.isNotEmpty).length;
}

String? parentDirectory(String workspace, String dir) {
  final w = normalizePath(workspace);
  final d = normalizePath(dir);
  if (d == w || !isPathInside(workspace, dir)) return null;
  final segs = d.substring(w.length + 1).split('/').where((s) => s.isNotEmpty).toList();
  final parent = segs.sublist(0, segs.length - 1);
  final base = workspace.replaceAll(RegExp(r'[\\/]+$'), '');
  if (parent.isEmpty) return base;
  final sep = dir.contains('\\') && !dir.contains('/') ? '\\' : '/';
  return '$base$sep${parent.join(sep)}';
}

int _cmpName(String a, String b) {
  final c = a.toLowerCase().compareTo(b.toLowerCase());
  return c != 0 ? c : a.compareTo(b);
}

/// Adds virtual rows for git-deleted files (no readdir entry exists).
Map<String, List<TreeNode>> addDeletedGitRows({
  required String rootPath,
  required Map<String, List<TreeNode>> childrenByDirectory,
  required Map<String, GitStatus> statusByPath,
}) {
  Map<String, List<TreeNode>>? next;
  for (final e in statusByPath.entries) {
    if (e.value != GitStatus.deleted) continue;
    final parent = parentDirectory(rootPath, e.key);
    if (parent == null) continue;
    final current = (next ?? childrenByDirectory)[parent];
    if (current == null) continue;
    if (current.any((c) => pathsEqual(c.path, e.key))) continue;
    final merged = [
      ...current,
      TreeNode(
        path: e.key,
        name: pathLeaf(e.key),
        type: EntryType.file,
        depth: directoryChildDepth(rootPath, parent),
      ),
    ]..sort((l, r) {
        if (l.type != r.type) return l.type == EntryType.directory ? -1 : 1;
        return _cmpName(l.name, r.name);
      });
    next ??= Map.of(childrenByDirectory);
    next[parent] = merged;
  }
  return next ?? childrenByDirectory;
}

bool _flattenable(TreeNode? n) => n != null && n.type == EntryType.directory && !n.isSymbolicLink;

List<TreeRow> flattenTreeRows({
  required String rootPath,
  required Map<String, List<TreeNode>> childrenByDirectory,
  required Set<String> expandedPaths,
  required Set<String> loadedDirectoryPaths,
  Set<String> loadingDirectoryPaths = const {},
  Map<String, String> errorByDirectory = const {},
  bool flattenEmptyDirectories = false,
}) {
  final rows = <TreeRow>[];
  ({TreeNode node, List<String>? compacted, int offset}) compact(TreeNode node) {
    if (!flattenEmptyDirectories || !_flattenable(node)) {
      return (node: node, compacted: null, offset: 0);
    }
    final nodes = [node];
    var cur = node;
    while (loadedDirectoryPaths.contains(cur.path) &&
        !loadingDirectoryPaths.contains(cur.path) &&
        !errorByDirectory.containsKey(cur.path)) {
      final ch = childrenByDirectory[cur.path] ?? const [];
      if (ch.length != 1 || !_flattenable(ch.first)) break;
      cur = ch.first;
      nodes.add(cur);
    }
    if (nodes.length == 1) return (node: node, compacted: null, offset: 0);
    return (
      node: cur.copyWith(depth: node.depth, name: nodes.map((n) => n.name).join('/')),
      compacted: nodes.map((n) => n.path).toList(),
      offset: cur.depth - node.depth,
    );
  }

  void visit(String dir, int depthOffset) {
    for (final child in childrenByDirectory[dir] ?? const <TreeNode>[]) {
      final c = compact(child.copyWith(depth: child.depth - depthOffset));
      final represented = c.compacted ?? [c.node.path];
      final expanded = represented.any(expandedPaths.contains);
      rows.add(TreeRow(
        node: c.node,
        expanded: expanded,
        loaded: loadedDirectoryPaths.contains(c.node.path),
        loading: loadingDirectoryPaths.contains(c.node.path),
        error: errorByDirectory[c.node.path],
        compactedPaths: c.compacted,
      ));
      if (c.node.type == EntryType.directory && expanded) {
        visit(c.node.path, depthOffset + c.offset);
      }
    }
  }

  visit(rootPath, 0);
  return rows;
}

bool _changed(TreeRow r, Map<String, GitStatus> m) {
  final s = gitStatusFor(m, r.path);
  if (s != null && s != GitStatus.ignored) return true;
  return r.isDirectory && directoryGitStatuses(m, r.path).isNotEmpty;
}

/// Port of filterWorkspaceFileTreeRows: name search keeping ancestors and
/// descendants of matched directories; optional changed-only filter first.
List<TreeRow> filterTreeRows({
  required List<TreeRow> rows,
  required String searchQuery,
  required bool changedOnly,
  required Map<String, GitStatus> statusByPath,
}) {
  final base = changedOnly ? rows.where((r) => _changed(r, statusByPath)).toList() : rows;
  final q = searchQuery.trim().toLowerCase();
  if (q.isEmpty) return base;
  final matched = base.where((r) => r.name.toLowerCase().contains(q)).toList();
  if (matched.isEmpty) return [];
  final matchedPaths = matched.map((r) => r.path).toSet();
  final matchedDirs = matched.where((r) => r.isDirectory).map((r) => r.path).toList();
  return base.where((r) {
    if (matchedPaths.contains(r.path)) return true;
    if (r.isDirectory && matched.any((m) => isPathInside(r.path, m.path))) return true;
    return matchedDirs.any((d) => isPathInside(d, r.path));
  }).toList();
}

/// Search hits come from a flat index: rows show relative paths at depth 0.
class SearchEntry {
  const SearchEntry({required this.path, required this.relativePath, required this.type});
  final String path;
  final String relativePath;
  final EntryType type;
}

List<TreeRow> rowsFromSearchEntries(List<SearchEntry> entries) => [
  for (final e in entries)
    TreeRow(
      node: TreeNode(path: e.path, name: e.relativePath, type: e.type, depth: 0),
    ),
];

List<String> searchDirectoryRevealPaths({required String workspacePath, required String directoryPath}) {
  if (!isPathInside(workspacePath, directoryPath)) return [];
  return [...ancestorDirectories(workspacePath, directoryPath), directoryPath];
}

const double kTreeRowHeight = 28;

class StickyFolder {
  const StickyFolder(this.row, this.index);
  final TreeRow row;
  final int index;
}

/// Port of getWorkspaceFileTreeStickyFolders (row height 28, no gap).
List<StickyFolder> stickyFolders({
  required List<TreeRow> rows,
  required double scrollOffset,
  bool enabled = true,
  double rowHeight = kTreeRowHeight,
}) {
  if (!enabled || rows.isEmpty || scrollOffset <= 0.5) return [];
  var sticky = <StickyFolder>[];
  for (var it = 0; it <= rows.length; it++) {
    final probeOffset = scrollOffset + sticky.length * rowHeight;
    final probeIndex = math.min(rows.length - 1, (probeOffset / rowHeight).floor());
    final probe = rows[probeIndex];
    final ancestors = <StickyFolder>[];
    final canStick = probe.isDirectory && probe.expanded;
    var depth = canStick ? probe.depth : probe.depth - 1;
    for (var i = canStick ? probeIndex : probeIndex - 1; i >= 0 && depth >= 0; i--) {
      final r = rows[i];
      if (!r.isDirectory || !r.expanded) continue;
      if (r.depth == depth) {
        ancestors.add(StickyFolder(r, i));
        depth = r.depth - 1;
      }
    }
    final reversed = ancestors.reversed.toList();
    final next = <StickyFolder>[];
    for (var k = 0; k < reversed.length; k++) {
      final rowStart = reversed[k].index * rowHeight;
      final boundary = scrollOffset + k * rowHeight;
      if (rowStart <= boundary + 0.5) next.add(reversed[k]);
    }
    if (next.length == sticky.length) return next;
    sticky = next;
  }
  return sticky;
}

bool isHtmlFile(TreeRow r) => !r.isDirectory && RegExp(r'\.(?:html|htm)$', caseSensitive: false).hasMatch(r.path);

/// Source kinds the preview pane understands (codeViewer.ts subset).
enum ViewerKind { file, image, media, document }

class ViewerSource {
  const ViewerSource({required this.kind, required this.title, required this.path, this.mediaType});
  final ViewerKind kind;
  final String title;
  final String path;
  final String? mediaType;
}

const _imageTypes = {
  'png': 'image/png', 'jpg': 'image/jpeg', 'jpeg': 'image/jpeg', 'gif': 'image/gif',
  'webp': 'image/webp', 'bmp': 'image/bmp', 'ico': 'image/x-icon', 'avif': 'image/avif',
  'svg': 'image/svg+xml',
};
const _documentExt = {'docx', 'pptx', 'xlsx', 'xlsm'};
const _mediaExt = {'mp4', 'webm', 'mov', 'mkv', 'mp3', 'wav', 'ogg', 'm4a', 'flac'};

String? _ext(String p) {
  final leaf = pathLeaf(p);
  final i = leaf.lastIndexOf('.');
  return i <= 0 ? null : leaf.substring(i + 1).toLowerCase();
}

/// SVG stays a text file (editable source), other images preview as images.
ViewerSource viewerSourceForFile(String path) {
  final title = pathLeaf(path);
  final ext = _ext(path);
  final mt = ext == null ? null : _imageTypes[ext];
  if (mt != null && mt != 'image/svg+xml') {
    return ViewerSource(kind: ViewerKind.image, title: title, path: path, mediaType: mt);
  }
  if (ext != null && _mediaExt.contains(ext)) {
    return ViewerSource(kind: ViewerKind.media, title: title, path: path);
  }
  if (ext != null && _documentExt.contains(ext)) {
    return ViewerSource(kind: ViewerKind.document, title: title, path: path);
  }
  return ViewerSource(kind: ViewerKind.file, title: title, path: path);
}

/// Directory browser helpers (DirectoryBrowser.tsx exports).
class DirEntry {
  const DirEntry({required this.path, required this.name, required this.type, this.isSymbolicLink = false});
  final String path;
  final String name;
  final EntryType type;
  final bool isSymbolicLink;
}

List<DirEntry> filterDirectoryBrowserEntries(List<DirEntry> e) =>
    e.where((x) => x.type == EntryType.directory).toList();

bool isSymlinkDirectory(DirEntry e) => e.type == EntryType.directory && e.isSymbolicLink;
