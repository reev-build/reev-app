import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_icons/reev_file_icons.dart';

import 'bidi_text.dart';
import 'model.dart';
import 'strings.dart';

Color? gitTextColor(ReevColors c, GitStatus? s) => switch (s) {
  GitStatus.added => c.gitAdded,
  GitStatus.untracked => c.gitUntracked,
  GitStatus.deleted => c.gitDeleted,
  GitStatus.ignored => c.gitIgnored,
  GitStatus.renamed => c.gitRenamed,
  GitStatus.modified => c.gitModified,
  null => null,
};

Color gitDotColor(ReevColors c, GitStatus? s) =>
    (gitTextColor(c, s) ?? c.gitDescendant).withValues(alpha: 0.6);

/// Row height scales with the user's text scale so 2.0x never overflows.
double treeRowHeight(BuildContext context) {
  final scaled = MediaQuery.textScalerOf(context).scale(14) * 1.45 + 6;
  return scaled > kTreeRowHeight ? scaled : kTreeRowHeight;
}

/// What a row's menu can ask for. Every value must have a destination: the
/// tree carries out [treeHandledRowActions] itself and forwards the rest to the
/// host's onMenuAction. Open with, Open in file manager and Add to chat were
/// removed - on Android none of them had anything to call, and an item that
/// does nothing is worse than an item that is not there.
enum RowMenuAction {
  open,
  openInBrowser,
  copyAbsolutePath,
  copyRelativePath,
  rename,
  delete,
  newFile,
  newFolder,
}

/// The actions [FileTree] performs itself before forwarding to the host, so a
/// host's handler map does not need them. A host test unions this set with its
/// own handlers and compares it against [RowMenuAction.values]: if this enum
/// grows, that test fails until the new action has somewhere to go.
const treeHandledRowActions = {
  RowMenuAction.open,
  RowMenuAction.openInBrowser,
};

/// One file-tree row (WorkspaceFileTreeRowView.tsx): 28px tall, 12px depth
/// step + 8px base inset, hierarchy guide lines, chevron for directories (no
/// folder icon, like the original), name with dim "/" separators for
/// compacted chains, trailing git letter or descendant dot, spinner/warning.
class FileTreeRowView extends StatelessWidget {
  const FileTreeRowView({
    super.key,
    required this.row,
    required this.strings,
    this.selected = false,
    this.gitStatus,
    this.directoryStatuses = const [],
    this.onSelect,
    this.onToggle,
    this.onOpen,
    this.onMenuAction,
    this.canOpenInBrowser = false,
  });

  final TreeRow row;
  final ExplorerStrings strings;
  final bool selected;
  final GitStatus? gitStatus;
  final List<GitStatus> directoryStatuses;
  final ValueChanged<TreeRow>? onSelect;
  final ValueChanged<TreeRow>? onToggle;
  final ValueChanged<TreeRow>? onOpen;
  final void Function(TreeRow row, RowMenuAction action)? onMenuAction;
  final bool canOpenInBrowser;

  bool get _deleted => isDeletedFile(row.type, gitStatus);

  void _tap() {
    onSelect?.call(row);
    if (row.isDirectory) {
      onToggle?.call(row);
    } else if (!_deleted) {
      onOpen?.call(row);
    }
  }

  Future<void> _menu(BuildContext context, Offset global) async {
    onSelect?.call(row);
    final colors = context.colors;
    final box = Overlay.of(context).context.findRenderObject()! as RenderBox;
    final pos = RelativeRect.fromRect(
      Rect.fromPoints(global, global),
      Offset.zero & box.size,
    );
    final style = context.typography.base.copyWith(color: colors.foreground);
    PopupMenuItem<RowMenuAction> item(RowMenuAction a, String l, {bool enabled = true}) =>
        PopupMenuItem(value: a, enabled: enabled, height: 36, child: Text(l, style: style));
    final v = await showMenu<RowMenuAction>(
      context: context,
      position: pos,
      color: colors.menu,
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: context.shape.xlRadius,
        side: BorderSide(color: context.glass.surfaceBorder),
      ),
      // Only what can actually happen. Open is carried out by the tree, the
      // copy pair and the edit block by the host through onMenuAction.
      items: [
        item(RowMenuAction.open, strings.open, enabled: !_deleted),
        if (canOpenInBrowser) item(RowMenuAction.openInBrowser, strings.openInBrowser),
        const PopupMenuDivider(height: 8),
        item(RowMenuAction.copyAbsolutePath, strings.copyAbsolutePath),
        item(RowMenuAction.copyRelativePath, strings.copyRelativePath),
        if (strings.edit != null) ...[
          const PopupMenuDivider(height: 8),
          if (row.isDirectory) ...[
            item(RowMenuAction.newFile, strings.edit!.newFile),
            item(RowMenuAction.newFolder, strings.edit!.newFolder),
          ],
          item(RowMenuAction.rename, strings.edit!.rename),
          item(RowMenuAction.delete, strings.edit!.delete),
        ],
      ],
    );
    if (v != null) onMenuAction?.call(row, v);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final shape = context.shape;
    final h = treeRowHeight(context);
    final display = rowDisplayGitStatus(gitStatus, directoryStatuses);
    final nameColor = gitTextColor(colors, display) ?? colors.foreground;
    final letter = gitStatus == null ? null : gitStatusIndicator(gitStatus!);
    final showDot = !row.loading && directoryStatuses.isNotEmpty;
    final startInset = row.depth * 12.0 + 8;
    final segs = row.name.split('/');

    final nameStyle = t.base.copyWith(color: nameColor);
    final Widget name;
    if (segs.length > 1) {
      // Compact "a/b/c": LTR run, Arabic segments isolated, "/" muted, on the start edge.
      name = BidiName(
        row.name,
        style: nameStyle,
        spans: [
          for (var i = 0; i < segs.length; i++) ...[
            if (i > 0) TextSpan(text: '/', style: TextStyle(color: colors.foregroundSubtlest)),
            TextSpan(text: hasRtlChars(segs[i]) ? '\u2068${segs[i]}\u2069' : segs[i]),
          ],
        ],
        isPath: true,
      );
    } else {
      name = BidiName(row.name, style: nameStyle);
    }

    final content = Semantics(
      button: true,
      selected: selected,
      expanded: row.isDirectory ? row.expanded : null,
      label: row.name,
      // Context menu was long-press-start only, which assistive tech cannot trigger.
      onLongPress: () {
        final box = context.findRenderObject() as RenderBox?;
        if (box != null) _menu(context, box.localToGlobal(box.size.center(Offset.zero)));
      },
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: _tap,
        onSecondaryTapDown: (d) => _menu(context, d.globalPosition),
        onLongPressStart: (d) => _menu(context, d.globalPosition),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 4),
          child: Container(
            key: ValueKey('tree-row-${row.path}'),
            height: h,
            decoration: BoxDecoration(
              borderRadius: shape.lgRadius,
              border: Border.all(
                color: selected ? colors.inputBorderFocused : const Color(0x00000000),
              ),
            ),
            child: Stack(
              children: [
                if (row.depth > 0)
                  PositionedDirectional(
                    start: 10,
                    top: -1,
                    bottom: -1,
                    width: row.depth * 12.0,
                    child: CustomPaint(painter: _GuidePainter(colors.border, Directionality.of(context))),
                  ),
                Padding(
                  padding: EdgeInsetsDirectional.only(start: startInset - 1, end: 7),
                  child: Row(
                    children: [
                      if (row.isDirectory)
                        SizedBox(
                          width: 16,
                          height: 16,
                          child: Center(
                            child: AnimatedRotation(
                              turns: row.expanded
                                  ? (Directionality.of(context) == TextDirection.rtl ? -0.25 : 0.25)
                                  : 0,
                              duration: const Duration(milliseconds: 120),
                              child: Icon(
                                // Explicit by direction, never auto-mirrored (no double flip).
                                Directionality.of(context) == TextDirection.rtl ? Icons.chevron_left : Icons.chevron_right,
                                textDirection: TextDirection.ltr,
                                size: 12,
                                color: colors.foregroundSubtlest,
                              ),
                            ),
                          ),
                        )
                      else
                        // Files keep the chevron slot empty so every name
                        // starts at the same offset.
                        const SizedBox(width: 16),
                      const SizedBox(width: 2),
                      // Original per-type file/folder SVG icon.
                      ReevFileIcon(path: row.path, isDirectory: row.isDirectory, size: 16),
                      const SizedBox(width: 4),
                      // Fixed-width status slot, reserved even when clean, so every
                      // name starts at the same offset regardless of M/A/D/U or dot.
                      SizedBox(
                        key: ValueKey('tree-status-slot-${row.path}'),
                        width: MediaQuery.textScalerOf(context).scale(14),
                        child: Center(
                          child: letter != null
                              ? Tooltip(
                                  message: strings.gitLabel(gitStatus!.name),
                                  child: Text(
                                    letter,
                                    style: t.monoBase.copyWith(
                                      fontWeight: FontWeight.w700,
                                      height: 1,
                                      color: gitTextColor(colors, gitStatus)!.withValues(
                                        alpha: gitStatus == GitStatus.ignored ? 1 : 0.7,
                                      ),
                                    ),
                                  ),
                                )
                              : showDot
                                  ? Tooltip(
                                      message: directoryStatuses.map((s) => strings.gitLabel(s.name)).join(', '),
                                      child: Container(
                                        width: 6,
                                        height: 6,
                                        decoration: BoxDecoration(
                                          shape: BoxShape.circle,
                                          color: gitDotColor(colors, directoryStatuses.first),
                                        ),
                                      ),
                                    )
                                  : null,
                        ),
                      ),
                      const SizedBox(width: 4),
                      Expanded(child: name),
                      if (row.loading) ...[
                        const SizedBox(width: 8),
                        SizedBox(
                          width: 12,
                          height: 12,
                          child: CircularProgressIndicator(
                            strokeWidth: 1.5,
                            color: colors.foregroundSubtlest,
                          ),
                        ),
                      ] else if (row.error != null) ...[
                        const SizedBox(width: 8),
                        Icon(Icons.error_outline, size: 12, color: colors.warning),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
    return content;
  }
}

/// repeating 1px line every 12px, at x = 5 inside each step.
class _GuidePainter extends CustomPainter {
  _GuidePainter(this.color, this.dir);
  final Color color;
  final TextDirection dir;
  @override
  void paint(Canvas canvas, Size size) {
    final p = Paint()..color = color..strokeWidth = 1;
    final n = (size.width / 12).round();
    for (var i = 0; i < n; i++) {
      final x = dir == TextDirection.rtl ? size.width - (i * 12 + 5.5) : i * 12 + 5.5;
      canvas.drawLine(Offset(x, 0), Offset(x, size.height), p);
    }
  }

  @override
  bool shouldRepaint(_GuidePainter o) => o.color != color || o.dir != dir;
}
