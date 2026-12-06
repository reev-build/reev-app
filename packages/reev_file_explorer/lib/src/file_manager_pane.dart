import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'code_viewer_entry.dart';
import 'file_tree.dart';
import 'hit_target.dart';
import 'file_tree_row.dart';
import 'model.dart';
import 'strings.dart';

/// File manager pane (FileManagerPane in WorkspaceFileTree.tsx):
/// 40px header ("Files" title when nothing is open, nav toggle at the end),
/// preview panel + directory panel (192 default, min 160, max 60%). Below
/// 384px (or on the mobile overlay) the navigation replaces the preview; once
/// a file is chosen in compact mode the navigation closes automatically.
/// The directory panel sits at the END edge, so RTL mirrors it to the left.
class FileManagerPane extends StatefulWidget {
  const FileManagerPane({
    super.key,
    required this.controller,
    required this.strings,
    this.source,
    this.content = const ViewerContent.loading(),
    this.mobileOverlay = false,
    this.navigationOpenPreference,
    this.onNavigationOpenChanged,
    this.onNavigate,
    this.onCloseViewer,
    this.imageBuilder,
    this.documentBuilder,
    this.onOpenExternal,
    this.onOpenBrowserUrl,
    this.onMenuAction,
    this.onCopyWorkspacePath,
    this.onEdit,
    this.editorBuilder,
  });

  final FileTreeController controller;
  final ExplorerStrings strings;
  final ViewerSource? source;
  final ViewerContent content;
  final bool mobileOverlay;

  /// Stored per-workspace user preference; null = default (open).
  final bool? navigationOpenPreference;
  final ValueChanged<bool>? onNavigationOpenChanged;
  final ValueChanged<ViewerSource>? onNavigate;
  final VoidCallback? onCloseViewer;
  final WidgetBuilder? imageBuilder;
  final WidgetBuilder? documentBuilder;
  final VoidCallback? onOpenExternal;
  final ValueChanged<String>? onOpenBrowserUrl;
  final void Function(TreeRow, RowMenuAction)? onMenuAction;
  final VoidCallback? onCopyWorkspacePath;
  final VoidCallback? onEdit;

  /// When set (and a file is open) replaces the read-only viewer.
  final WidgetBuilder? editorBuilder;

  @override
  State<FileManagerPane> createState() => _FileManagerPaneState();
}

class _FileManagerPaneState extends State<FileManagerPane> {
  double _dirWidth = 192;
  bool? _compactOverride;

  @override
  void initState() {
    super.initState();
    if (widget.mobileOverlay) _compactOverride = widget.source == null;
  }

  void _toggle(bool currentlyOpen) {
    widget.onNavigationOpenChanged?.call(!currentlyOpen);
    setState(() => _compactOverride = null);
    // Without a store the preference is local.
    if (widget.onNavigationOpenChanged == null) {
      setState(() => _compactOverride = !currentlyOpen);
    }
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final s = widget.strings;
    return LayoutBuilder(
      builder: (context, box) {
        final narrow = widget.mobileOverlay || box.maxWidth < 384;
        final pref = widget.navigationOpenPreference;
        final open = narrow
            ? (_compactOverride ??
                  pref ??
                  (!widget.mobileOverlay || widget.source == null))
            : (_compactOverride ?? pref ?? true);
        final canNavigate =
            widget.source == null || widget.source!.path.isNotEmpty;
        final showNav = canNavigate && open;
        final navOnly = showNav && narrow;
        final maxDir = navOnly ? box.maxWidth : box.maxWidth * 0.6;
        final dirW = navOnly
            ? box.maxWidth
            : _dirWidth.clamp(160.0, maxDir < 160 ? 160.0 : maxDir);
        final headerH = CodeViewerEntry.treeHeader(context);

        final nav = SizedBox(
          width: dirW,
          child: Container(
            color: colors.sidebar.withValues(alpha: 0.0),
            child: FileTree(
              controller: widget.controller,
              strings: s,
              onOpenBrowserUrl: widget.onOpenBrowserUrl,
              onCopyWorkspacePath: widget.onCopyWorkspacePath,
              onMenuAction: widget.onMenuAction,
              activePreviewPath: widget.source?.path,
              onOpenPreview: (src) {
                widget.onNavigate?.call(src);
                if (narrow) setState(() => _compactOverride = false);
              },
            ),
          ),
        );

        final preview = widget.source != null && widget.editorBuilder != null
            ? Builder(builder: widget.editorBuilder!)
            : widget.source != null
            ? CodeViewerEntry(
                source: widget.source!,
                content: widget.content,
                strings: s,
                onClose: widget.onCloseViewer,
                onEdit: widget.onEdit,
                workspacePath: widget.controller.workspacePath,
                imageBuilder: widget.imageBuilder,
                documentBuilder: widget.documentBuilder,
                onOpenExternal: widget.onOpenExternal,
              )
            : Center(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.folder_open,
                        size: 24,
                        color: colors.foregroundSubtle,
                      ),
                      const SizedBox(height: 12),
                      Text(
                        s.fileManagerEmpty,
                        textAlign: TextAlign.center,
                        style: t.base.copyWith(color: colors.foregroundSubtle),
                      ),
                    ],
                  ),
                ),
              );

        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Container(
              height: headerH,
              decoration: BoxDecoration(
                color: fadeColor(colors.surface, 0.3),
                border: Border(bottom: BorderSide(color: colors.border)),
              ),
              child: Row(
                children: [
                  Expanded(
                    // mobileOverlay: the side-pane tab strip already carries
                    // the "Files" label; the internal title duplicated it.
                    child: widget.source == null && !widget.mobileOverlay
                        ? Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 12),
                            child: Semantics(
                              header: true,
                              child: Text(
                                s.fileManagerTitle,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: t.base.copyWith(
                                  color: colors.foregroundSubtle,
                                ),
                              ),
                            ),
                          )
                        : const SizedBox.shrink(),
                  ),
                  if (canNavigate)
                    Container(
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      decoration: BoxDecoration(
                        border: BorderDirectional(
                          start: BorderSide(color: colors.border),
                        ),
                      ),
                      alignment: Alignment.center,
                      child: MinHitTarget(
                        minSize: 48,
                        child: Tooltip(
                          message: showNav
                              ? s.hideNavigation
                              : s.showNavigation,
                          child: Semantics(
                            button: true,
                            expanded: showNav,
                            label: showNav
                                ? s.hideNavigation
                                : s.showNavigation,
                            child: InkWell(
                              borderRadius: context.shape.lgRadius,
                              onTap: () => _toggle(showNav),
                              child: SizedBox(
                                width: 28,
                                height: 28,
                                child: Icon(
                                  // Panel sits at the end edge: icon flips with direction.
                                  (showNav !=
                                          (Directionality.of(context) ==
                                              TextDirection.rtl))
                                      ? Icons.keyboard_double_arrow_right
                                      : Icons.keyboard_double_arrow_left,
                                  textDirection: TextDirection.ltr,
                                  size: 16,
                                  color: colors.foregroundSubtle,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            Expanded(
              child: Row(
                children: [
                  if (!navOnly) Expanded(child: ClipRect(child: preview)),
                  if (showNav && !navOnly)
                    _NavResizeHandle(
                      label: s.resizeNavigation,
                      // Positive = grow START pane (preview) -> shrink directory.
                      onDelta: (d) => setState(
                        () => _dirWidth = (_dirWidth - d).clamp(
                          160.0,
                          box.maxWidth * 0.6,
                        ),
                      ),
                    ),
                  if (showNav)
                    DecoratedBox(
                      position: DecorationPosition.foreground,
                      decoration: BoxDecoration(
                        border: BorderDirectional(
                          start: navOnly
                              ? BorderSide.none
                              : BorderSide(color: colors.border),
                        ),
                      ),
                      child: nav,
                    ),
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}

/// Thin 1px divider with a wider invisible drag target (resizable.tsx handle:
/// border and drag highlight share the centre line). Drag, arrow keys and
/// semantics increase/decrease are all RTL-corrected.
class _NavResizeHandle extends StatefulWidget {
  const _NavResizeHandle({required this.label, required this.onDelta});
  final String label;
  final ValueChanged<double> onDelta;
  @override
  State<_NavResizeHandle> createState() => _NavResizeHandleState();
}

class _NavResizeHandleState extends State<_NavResizeHandle> {
  bool _active = false;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    double fix(double d) => rtl ? -d : d;
    return Semantics(
      label: widget.label,
      onIncrease: () => widget.onDelta(fix(16)),
      onDecrease: () => widget.onDelta(fix(-16)),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragStart: (_) => setState(() => _active = true),
        onHorizontalDragEnd: (_) => setState(() => _active = false),
        onHorizontalDragUpdate: (d) => widget.onDelta(fix(d.delta.dx)),
        child: MouseRegion(
          cursor: SystemMouseCursors.resizeColumn,
          child: SizedBox(
            width: 8,
            child: Center(
              child: Container(
                width: _active ? 2 : 1,
                color: _active ? colors.inputBorderFocused : Colors.transparent,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
