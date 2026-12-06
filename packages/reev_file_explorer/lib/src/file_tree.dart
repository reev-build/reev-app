import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'file_tree_row.dart';
import 'hit_target.dart';
import 'model.dart';
import 'strings.dart';

class GitSnapshot {
  const GitSnapshot({
    required this.available,
    this.changes = const [],
    this.ignoredPaths = const [],
  });
  final bool available;
  final List<GitChange> changes;
  final List<String> ignoredPaths;
}

/// Backing services. The app implements these over the REEV RPC layer.
abstract interface class FileTreeDataSource {
  Future<List<TreeNode>> readDirectory(String path, int childDepth);
  Future<GitSnapshot> gitStatus();
}

/// State holder: lazy-loaded directories, expansion, search, changed-only
/// filter, git status overlay. Mirrors useWorkspaceFileTreeData.
class FileTreeController extends ChangeNotifier {
  FileTreeController({
    required this.workspacePath,
    required this.source,
    this.flattenEmptyDirectories = true,
    this.searchIndex,
  });

  final String workspacePath;
  final FileTreeDataSource source;
  final bool flattenEmptyDirectories;

  /// Flat index of all workspace entries for search (listWorkspaceFiles).
  final Future<List<SearchEntry>> Function()? searchIndex;

  final Map<String, List<TreeNode>> _children = {};
  final Set<String> expanded = {};
  final Set<String> _loaded = {};
  final Set<String> _loading = {};
  final Map<String, String> _errors = {};
  Map<String, GitStatus> gitStatusByPath = {};
  Set<String> ignoredPathSet = {};
  bool gitAvailable = false;
  bool showChangedOnly = false;
  bool refreshing = false;
  bool rootLoaded = false;
  String? rootError;
  String? selectedPath;
  String _query = '';
  List<SearchEntry>? _index;
  bool searchLoading = false;

  String get query => _query;
  bool get hasQuery => _query.trim().isNotEmpty;
  bool get initialLoading => !rootLoaded && rootError == null;

  Future<void> init() async {
    await Future.wait([loadDirectory(workspacePath, 0), _loadGit()]);
  }

  Future<void> _loadGit() async {
    try {
      final g = await source.gitStatus();
      gitAvailable = g.available;
      gitStatusByPath = g.available ? buildGitStatusByPath(g.changes) : {};
      ignoredPathSet = g.ignoredPaths.map(normalizePath).toSet();
      if (!g.available) showChangedOnly = false;
    } catch (_) {
      gitAvailable = false;
    }
    notifyListeners();
  }

  Future<void> loadDirectory(
    String path,
    int depth, {
    bool silent = false,
  }) async {
    if (_loading.contains(path)) return;
    if (!silent) _loading.add(path);
    _errors.remove(path);
    notifyListeners();
    try {
      final nodes = await source.readDirectory(path, depth);
      _children[path] = nodes;
      _loaded.add(path);
      // Preload single plain-directory chains so they compact into one row
      // (symlinks excluded: self-links would recurse forever).
      if (flattenEmptyDirectories &&
          nodes.length == 1 &&
          nodes.first.type == EntryType.directory &&
          !nodes.first.isSymbolicLink) {
        await loadDirectory(nodes.first.path, depth + 1, silent: true);
      }
      if (pathsEqual(path, workspacePath)) {
        rootLoaded = true;
        rootError = null;
      }
    } catch (e) {
      _errors[path] = '$e';
      if (pathsEqual(path, workspacePath) && !rootLoaded) rootError = '$e';
    } finally {
      _loading.remove(path);
      notifyListeners();
    }
  }

  void select(String path) {
    selectedPath = path;
    notifyListeners();
  }

  /// Expands every directory between the workspace root and [path], then
  /// selects it. A file inside a collapsed directory is not in the tree at
  /// all, so selecting it alone would highlight nothing: the ancestors have to
  /// be opened first, the way revealing a file in an editor works.
  Future<void> revealFile(String path) async {
    if (!isPathInside(workspacePath, path)) {
      // Outside the root there is no row to open; still mark it selected so
      // the tree and whatever opened it agree on what is current.
      select(path);
      return;
    }
    final root = normalizePath(workspacePath);
    final rest = normalizePath(path).substring(root.length);
    final parts = rest.split('/').where((s) => s.isNotEmpty).toList();
    if (parts.isNotEmpty) parts.removeLast(); // the file itself
    var dir = root;
    for (final part in parts) {
      dir = '$dir/$part';
      expanded.add(dir);
      await loadDirectory(dir, directoryChildDepth(workspacePath, dir));
    }
    select(path);
  }

  Future<void> toggle(TreeRow row) async {
    if (!row.isDirectory) return;
    if (hasQuery) return revealSearchDirectory(row);
    if (expanded.contains(row.path)) {
      for (final p in row.compactedPaths ?? [row.path]) {
        expanded.remove(p);
      }
      notifyListeners();
      return;
    }
    expanded.add(row.path);
    notifyListeners();
    // Physical depth, not the compacted visual depth.
    await loadDirectory(row.path, directoryChildDepth(workspacePath, row.path));
  }

  Future<void> revealSearchDirectory(TreeRow row) async {
    final paths = searchDirectoryRevealPaths(
      workspacePath: workspacePath,
      directoryPath: row.path,
    );
    if (paths.isEmpty) return;
    selectedPath = row.path;
    expanded.addAll(paths);
    setQuery('');
    for (final p in paths) {
      await loadDirectory(p, directoryChildDepth(workspacePath, p));
    }
  }

  void setShowChangedOnly(bool v) {
    showChangedOnly = v;
    notifyListeners();
  }

  void setQuery(String q) {
    _query = q;
    notifyListeners();
    if (q.trim().isNotEmpty &&
        _index == null &&
        searchIndex != null &&
        !searchLoading) {
      searchLoading = true;
      searchIndex!().then((v) => _index = v).whenComplete(() {
        searchLoading = false;
        notifyListeners();
      });
    }
  }

  Future<void> refresh() async {
    refreshing = true;
    notifyListeners();
    final dirs = _loaded.toList();
    await Future.wait([
      for (final d in dirs)
        loadDirectory(d, directoryChildDepth(workspacePath, d)),
      _loadGit(),
    ]);
    _index = null;
    refreshing = false;
    notifyListeners();
  }

  /// Visible rows for the current query/filter state.
  List<TreeRow> get visibleRows {
    final children = addDeletedGitRows(
      rootPath: workspacePath,
      childrenByDirectory: _children,
      statusByPath: gitStatusByPath,
    );
    if (hasQuery) {
      final idx = _index;
      if (idx == null) return const [];
      final q = _query.trim().toLowerCase();
      final matches = idx
          .where((e) => e.relativePath.toLowerCase().contains(q))
          .toList();
      final rows = rowsFromSearchEntries(matches);
      return showChangedOnly
          ? filterTreeRows(
              rows: rows,
              searchQuery: '',
              changedOnly: true,
              statusByPath: gitStatusByPath,
            )
          : rows;
    }
    final rows = flattenTreeRows(
      rootPath: workspacePath,
      childrenByDirectory: children,
      expandedPaths: expanded,
      loadedDirectoryPaths: _loaded,
      loadingDirectoryPaths: _loading,
      errorByDirectory: _errors,
      flattenEmptyDirectories: flattenEmptyDirectories,
    );
    return filterTreeRows(
      rows: rows,
      searchQuery: '',
      changedOnly: showChangedOnly,
      statusByPath: gitStatusByPath,
    );
  }

  bool get searchBusy => hasQuery && (searchLoading || _index == null);
}

/// Workspace file tree panel (WorkspaceFileTree.tsx): optional back button,
/// search field, title row with More / changed-only / refresh, sticky open
/// folders, virtual-style list with 28px rows.
class FileTree extends StatefulWidget {
  const FileTree({
    super.key,
    required this.controller,
    required this.strings,
    this.workspaceName,
    this.onClose,
    this.onOpenPreview,
    this.onOpenBrowserUrl,
    this.onMenuAction,
    this.onCopyWorkspacePath,
    this.onOpenInFileManager,
    this.activePreviewPath,
  });

  final FileTreeController controller;
  final ExplorerStrings strings;
  final String? workspaceName;
  final VoidCallback? onClose;
  final ValueChanged<ViewerSource>? onOpenPreview;
  final ValueChanged<String>? onOpenBrowserUrl;
  final void Function(TreeRow row, RowMenuAction action)? onMenuAction;
  final VoidCallback? onCopyWorkspacePath;
  final VoidCallback? onOpenInFileManager;
  final String? activePreviewPath;

  @override
  State<FileTree> createState() => _FileTreeState();
}

class _FileTreeState extends State<FileTree> {
  final _scroll = ScrollController();
  final _search = TextEditingController();

  FileTreeController get c => widget.controller;
  ExplorerStrings get s => widget.strings;

  @override
  void initState() {
    super.initState();
    c.addListener(_rebuild);
    _scroll.addListener(_rebuild);
  }

  void _rebuild() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    c.removeListener(_rebuild);
    _scroll.dispose();
    _search.dispose();
    super.dispose();
  }

  void _openRow(TreeRow r) {
    if (r.isDirectory) {
      c.toggle(r);
      return;
    }
    widget.onOpenPreview?.call(viewerSourceForFile(r.path));
  }

  Widget _row(TreeRow r, ExplorerStrings s) {
    final own =
        gitStatusFor(c.gitStatusByPath, r.path) ??
        (c.ignoredPathSet.contains(normalizePath(r.path))
            ? GitStatus.ignored
            : null);
    return FileTreeRowView(
      row: r,
      strings: s,
      selected:
          c.selectedPath != null && pathsEqual(c.selectedPath!, r.path) ||
          (widget.activePreviewPath != null &&
              pathsEqual(widget.activePreviewPath!, r.path)),
      gitStatus: own,
      directoryStatuses: r.isDirectory
          ? directoryGitStatuses(c.gitStatusByPath, r.path)
          : const [],
      canOpenInBrowser: isHtmlFile(r) && widget.onOpenBrowserUrl != null,
      onSelect: (x) => c.select(x.path),
      onToggle: (x) => c.toggle(x),
      onOpen: _openRow,
      onMenuAction: (row, a) {
        if (a == RowMenuAction.open) _openRow(row);
        if (a == RowMenuAction.openInBrowser)
          widget.onOpenBrowserUrl?.call(row.path);
        widget.onMenuAction?.call(row, a);
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final rows = c.visibleRows;
    final rowH = treeRowHeight(context);
    final offset = _scroll.hasClients ? _scroll.offset : 0.0;
    final sticky = stickyFolders(
      rows: rows,
      scrollOffset: offset,
      enabled: !c.hasQuery,
      rowHeight: rowH,
    );
    final title = (widget.workspaceName?.trim().isNotEmpty ?? false)
        ? widget.workspaceName!.trim()
        : (pathLeaf(c.workspacePath).isNotEmpty
              ? pathLeaf(c.workspacePath)
              : s.workspaceTitle);

    Widget body;
    if (c.rootError != null && !c.hasQuery) {
      body = _Notice(
        icon: Icons.error_outline,
        title: s.readFailed,
        description: c.rootError,
      );
    } else if (c.initialLoading || c.searchBusy) {
      body = _Notice(icon: Icons.autorenew, title: s.loading);
    } else if (rows.isEmpty) {
      body = _Notice(
        icon: Icons.folder_copy_outlined,
        title: (c.hasQuery || c.showChangedOnly) ? s.noResults : s.empty,
      );
    } else {
      body = Stack(
        children: [
          ListView.builder(
            controller: _scroll,
            padding: const EdgeInsets.symmetric(horizontal: 4),
            itemExtent: rowH,
            itemCount: rows.length,
            itemBuilder: (_, i) => _row(rows[i], s),
          ),
          if (sticky.isNotEmpty)
            PositionedDirectional(
              top: 0,
              start: 4,
              end: 4,
              child: ClipRRect(
                borderRadius: context.shape.lgRadius,
                child: ColoredBox(
                  color: colors.background,
                  child: Column(
                    children: [
                      for (final f in sticky)
                        SizedBox(height: rowH, child: _row(f.row, s)),
                    ],
                  ),
                ),
              ),
            ),
        ],
      );
    }

    return Material(
      color: const Color(0x00000000),
      child: DefaultTextStyle(
        style: t.base.copyWith(color: colors.foreground),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (widget.onClose != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(8, 12, 8, 12),
                child: InkWell(
                  onTap: widget.onClose,
                  borderRadius: context.shape.xlRadius,
                  child: Padding(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 10,
                      vertical: 10,
                    ),
                    child: Row(
                      children: [
                        Icon(
                          Directionality.of(context) == TextDirection.rtl
                              ? Icons.arrow_forward
                              : Icons.arrow_back,
                          textDirection: TextDirection.ltr,
                          size: 16,
                          color: colors.foregroundSubtle,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            s.backToTasks,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: t.base.copyWith(
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              )
            else
              const SizedBox(height: 8),
            Padding(
              padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
              child: _SearchField(
                controller: _search,
                hint: s.searchPlaceholder,
                label: s.searchLabel,
                clearLabel: s.clearSearch,
                onChanged: c.setQuery,
                onClear: () {
                  _search.clear();
                  c.setQuery('');
                },
                showClear: c.query.isNotEmpty,
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
              child: Row(
                children: [
                  Expanded(
                    child: Padding(
                      padding: const EdgeInsetsDirectional.only(
                        start: 10,
                        end: 2,
                        top: 4,
                        bottom: 4,
                      ),
                      child: Text(
                        title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.base.copyWith(
                          fontWeight: FontWeight.w500,
                          color: colors.foregroundSubtlest,
                        ),
                      ),
                    ),
                  ),
                  _MoreMenu(
                    strings: s,
                    onOpenInFileManager: widget.onOpenInFileManager,
                    onCopyPath: widget.onCopyWorkspacePath,
                  ),
                  if (c.gitAvailable)
                    _IconBtn(
                      icon: Icons.commit,
                      tooltip: c.showChangedOnly
                          ? s.showAllFiles
                          : s.showChangedFiles,
                      active: c.showChangedOnly,
                      onTap: () => c.setShowChangedOnly(!c.showChangedOnly),
                    ),
                  _IconBtn(
                    icon: Icons.refresh,
                    tooltip: s.refresh,
                    spinning: c.refreshing,
                    onTap: c.refreshing ? null : c.refresh,
                  ),
                ],
              ),
            ),
            Expanded(child: body),
          ],
        ),
      ),
    );
  }
}

class _Notice extends StatelessWidget {
  const _Notice({required this.icon, required this.title, this.description});
  final IconData icon;
  final String title;
  final String? description;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 128),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Icon(icon, size: 16, color: colors.foregroundSubtlest),
              const SizedBox(height: 8),
              Text(
                title,
                textAlign: TextAlign.center,
                style: t.base.copyWith(
                  fontWeight: FontWeight.w500,
                  color: colors.foregroundSubtle,
                ),
              ),
              if (description != null) ...[
                const SizedBox(height: 8),
                Text(
                  description!,
                  textAlign: TextAlign.center,
                  style: t.base.copyWith(color: colors.foregroundSubtlest),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _SearchField extends StatelessWidget {
  const _SearchField({
    required this.controller,
    required this.hint,
    required this.label,
    required this.clearLabel,
    required this.onChanged,
    required this.onClear,
    required this.showClear,
  });
  final TextEditingController controller;
  final String hint, label, clearLabel;
  final ValueChanged<String> onChanged;
  final VoidCallback onClear;
  final bool showClear;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final shape = context.shape;
    final h = treeRowHeight(context);
    OutlineInputBorder b(Color c) => OutlineInputBorder(
      borderRadius: shape.lgRadius,
      borderSide: BorderSide(color: c),
    );
    return Semantics(
      label: label,
      textField: true,
      child: SizedBox(
        height: h + 4,
        child: TextField(
          controller: controller,
          onChanged: onChanged,
          style: t.base.copyWith(color: colors.foreground),
          decoration: InputDecoration(
            isDense: true,
            hintText: hint,
            hintStyle: t.base.copyWith(color: colors.foregroundSubtlest),
            filled: false,
            contentPadding: const EdgeInsets.symmetric(vertical: 0),
            prefixIcon: Icon(
              Icons.search,
              size: 14,
              color: colors.foregroundSubtlest,
            ),
            prefixIconConstraints: const BoxConstraints(
              minWidth: 28,
              minHeight: 28,
            ),
            suffixIcon: showClear
                ? IconButton(
                    tooltip: clearLabel,
                    padding: EdgeInsets.zero,
                    constraints: const BoxConstraints(
                      minWidth: 28,
                      minHeight: 28,
                    ),
                    onPressed: onClear,
                    icon: Icon(
                      Icons.close,
                      size: 12,
                      color: colors.foregroundSubtlest,
                    ),
                  )
                : null,
            enabledBorder: b(colors.inputBorder),
            focusedBorder: b(colors.inputBorderFocused),
            border: b(colors.inputBorder),
          ),
        ),
      ),
    );
  }
}

class _IconBtn extends StatelessWidget {
  const _IconBtn({
    required this.icon,
    required this.tooltip,
    this.onTap,
    this.active = false,
    this.spinning = false,
  });
  final IconData icon;
  final String tooltip;
  final VoidCallback? onTap;
  final bool active;
  final bool spinning;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return MinHitTarget(
      minSize: 48,
      child: Tooltip(
        message: tooltip,
        child: Semantics(
          button: true,
          toggled: active,
          label: tooltip,
          child: InkWell(
            onTap: onTap,
            borderRadius: context.shape.lgRadius,
            child: Container(
              width: 28,
              height: 28,
              decoration: BoxDecoration(
                color: active ? colors.selected : null,
                borderRadius: context.shape.lgRadius,
              ),
              child: Icon(
                icon,
                size: 14,
                color: active ? colors.foreground : colors.foregroundSubtle,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _MoreMenu extends StatelessWidget {
  const _MoreMenu({
    required this.strings,
    this.onOpenInFileManager,
    this.onCopyPath,
  });
  final ExplorerStrings strings;
  final VoidCallback? onOpenInFileManager;
  final VoidCallback? onCopyPath;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return PopupMenuButton<int>(
      tooltip: strings.more,
      color: colors.menu,
      elevation: 0,
      padding: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: context.shape.xlRadius,
        side: BorderSide(color: context.glass.surfaceBorder),
      ),
      onSelected: (v) =>
          v == 0 ? onOpenInFileManager?.call() : onCopyPath?.call(),
      itemBuilder: (_) => [
        PopupMenuItem(
          value: 0,
          enabled: onOpenInFileManager != null,
          height: 36,
          child: Row(
            children: [
              Icon(Icons.folder_open, size: 16, color: colors.foreground),
              const SizedBox(width: 8),
              Text(
                strings.reveal,
                style: t.base.copyWith(color: colors.foreground),
              ),
            ],
          ),
        ),
        PopupMenuItem(
          value: 1,
          // Disabled rather than dead when the host supplies no callback: a
          // menu item that looks live and does nothing is the defect this
          // whole round is about.
          enabled: onCopyPath != null,
          height: 36,
          child: Row(
            children: [
              Icon(Icons.copy, size: 16, color: colors.foreground),
              const SizedBox(width: 8),
              Text(
                strings.copyPath,
                style: t.base.copyWith(color: colors.foreground),
              ),
            ],
          ),
        ),
      ],
      child: SizedBox(
        width: 28,
        height: 28,
        child: Icon(Icons.more_horiz, size: 14, color: colors.foregroundSubtle),
      ),
    );
  }
}
