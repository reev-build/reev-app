import 'dart:math' as math;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'bidi_text.dart';
import 'hit_target.dart';
import 'model.dart';
import 'strings.dart';

/// Tailwind `bg-surface/30`: scale the token's own alpha, don't replace it.
Color fadeColor(Color c, double factor) => c.withValues(alpha: c.a * factor);

enum ViewerContentState { loading, ready, missing, binary, imageUnavailable }

class ViewerContent {
  const ViewerContent.loading()
    : state = ViewerContentState.loading,
      text = '',
      truncated = false;
  const ViewerContent.ready(this.text, {this.truncated = false})
    : state = ViewerContentState.ready;
  const ViewerContent.missing()
    : state = ViewerContentState.missing,
      text = '',
      truncated = false;
  const ViewerContent.binary()
    : state = ViewerContentState.binary,
      text = '',
      truncated = false;
  const ViewerContent.imageUnavailable()
    : state = ViewerContentState.imageUnavailable,
      text = '',
      truncated = false;
  final ViewerContentState state;
  final String text;

  /// The file is larger than the fetched window (host readTextFile
  /// truncated:true); the body shows a small truncated chip.
  final bool truncated;
}

/// Code viewer entry point: header (file icon, title, path, close) and a
/// read-only monospace body with a line-number gutter. Code is always LTR
/// even in RTL locales (the gutter stays on the left like the original).
/// Rich previews (pdf/office/markdown/diff) are separate tracks; this is the
/// entry the side pane opens from the tree.
class CodeViewerEntry extends StatelessWidget {
  const CodeViewerEntry({
    super.key,
    required this.source,
    required this.content,
    required this.strings,
    this.onClose,
    this.onEdit,
    this.workspacePath,
    this.imageBuilder,
    this.documentBuilder,
    this.onOpenExternal,
  });
  final ViewerSource source;
  final ViewerContent content;
  final ExplorerStrings strings;
  final VoidCallback? onClose;

  /// Shows an edit button in the header (text files that were fully read).
  final VoidCallback? onEdit;
  final String? workspacePath;
  final WidgetBuilder? imageBuilder;

  /// Rich body for ViewerKind.document (docx/pptx/xlsx) once content is ready.
  final WidgetBuilder? documentBuilder;

  /// Hands the file to another app (header action + the binary-state button).
  final VoidCallback? onOpenExternal;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final rel = workspacePath == null
        ? source.path
        : relativePath(workspacePath!, source.path);
    final header = Container(
      height: (onEdit != null || onOpenExternal != null)
          ? math.max(treeHeader(context), 48)
          : treeHeader(context),
      padding: const EdgeInsets.symmetric(horizontal: 12),
      decoration: BoxDecoration(
        color: fadeColor(colors.surface, 0.3),
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          Icon(
            Icons.description_outlined,
            size: 16,
            color: colors.foregroundSubtle,
          ),
          const SizedBox(width: 8),
          Expanded(
            child: BidiName(
              rel,
              isPath: true,
              style: t.base.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w500,
              ),
            ),
          ),
          if (onOpenExternal != null)
            Tooltip(
              message: strings.viewerOpenExternal,
              child: Semantics(
                button: true,
                label: strings.viewerOpenExternal,
                child: InkWell(
                  key: const ValueKey('viewer-open-external'),
                  onTap: onOpenExternal,
                  borderRadius: context.shape.lgRadius,
                  child: SizedBox(
                    width: 48,
                    height: 48,
                    child: Icon(
                      Icons.open_in_new,
                      size: 16,
                      color: colors.foregroundSubtle,
                    ),
                  ),
                ),
              ),
            ),
          if (onEdit != null)
            Tooltip(
              message: strings.viewerEdit,
              child: InkWell(
                onTap: onEdit,
                borderRadius: context.shape.lgRadius,
                child: SizedBox(
                  width: 48,
                  height: 48,
                  child: Icon(
                    Icons.edit_outlined,
                    size: 16,
                    color: colors.foregroundSubtle,
                  ),
                ),
              ),
            ),
          if (onClose != null)
            MinHitTarget(
              minSize: 48,
              child: Tooltip(
                message: strings.viewerClose,
                child: Semantics(
                  button: true,
                  label: strings.viewerClose,
                  child: InkWell(
                    onTap: onClose,
                    borderRadius: context.shape.lgRadius,
                    child: SizedBox(
                      width: 28,
                      height: 28,
                      child: Icon(
                        Icons.close,
                        size: 14,
                        color: colors.foregroundSubtle,
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );

    Widget msg(IconData i, String m, {bool action = false}) => Center(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(i, size: 24, color: colors.foregroundSubtlest),
            const SizedBox(height: 12),
            Text(
              m,
              textAlign: TextAlign.center,
              style: t.base.copyWith(color: colors.foregroundSubtle),
            ),
            if (action && onOpenExternal != null) ...[
              const SizedBox(height: 12),
              TextButton.icon(
                key: const ValueKey('viewer-open-external-body'),
                style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
                onPressed: onOpenExternal,
                icon: const Icon(Icons.open_in_new, size: 16),
                label: Text(strings.viewerOpenExternal),
              ),
            ],
          ],
        ),
      ),
    );

    final Widget body;
    switch (content.state) {
      case ViewerContentState.loading:
        body = msg(Icons.hourglass_empty, strings.viewerLoading);
      case ViewerContentState.missing:
        body = msg(Icons.error_outline, strings.viewerMissing);
      case ViewerContentState.binary:
        body = msg(Icons.data_object, strings.viewerBinary, action: true);
      case ViewerContentState.imageUnavailable:
        body = msg(
          Icons.image_not_supported_outlined,
          strings.viewerImageUnavailable,
          action: true,
        );
      case ViewerContentState.ready:
        body = source.kind == ViewerKind.image && imageBuilder != null
            ? Builder(builder: imageBuilder!)
            : source.kind == ViewerKind.document && documentBuilder != null
            ? Builder(builder: documentBuilder!)
            : _CodeBody(text: content.text);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        header,
        if (content.state == ViewerContentState.ready && content.truncated)
          _TruncatedChip(strings: strings),
        Expanded(child: body),
      ],
    );
  }

  static double treeHeader(BuildContext context) {
    final s = MediaQuery.textScalerOf(context).scale(14) * 1.45 + 14;
    return s > 40 ? s : 40;
  }
}

/// Small "truncated" chip under the viewer header (i18n convention
/// اقتُطع/مقتطع, like gitDiffTruncatedTitle).
class _TruncatedChip extends StatelessWidget {
  const _TruncatedChip({required this.strings});
  final ExplorerStrings strings;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
      decoration: BoxDecoration(
        color: fadeColor(colors.surface, 0.3),
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          Icon(Icons.content_cut, size: 12, color: colors.foregroundSubtle),
          const SizedBox(width: 6),
          Expanded(
            child: Text(
              // 256 KiB is the hub's real read clamp (reev-protocol files.rs
              // MAX_TEXT_READ_BYTES = 262144), so this is the most a truncated
              // read can have shown. It said 400 KiB, which was never true.
              '${strings.viewerTruncated} · ${strings.viewerTruncatedDetail('256 KiB')}',
              style: t.caption.copyWith(color: colors.foregroundSubtle),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
  }
}

class _CodeBody extends StatelessWidget {
  const _CodeBody({required this.text});
  final String text;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final style = context.typography.monoBase.copyWith(
      color: colors.foreground,
      height: 1.5,
    );
    final lines = text.split('\n');
    final gutterW =
        (lines.length.toString().length * 9.0 + 20) *
        MediaQuery.textScalerOf(context).scale(1);
    return Directionality(
      textDirection: TextDirection.ltr,
      child: ListView.builder(
        padding: const EdgeInsets.symmetric(vertical: 8),
        itemCount: lines.length,
        itemBuilder: (_, i) => Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: gutterW,
              child: Padding(
                padding: const EdgeInsets.only(right: 12),
                child: Text(
                  '${i + 1}',
                  textAlign: TextAlign.right,
                  style: style.copyWith(color: colors.foregroundSubtlest),
                ),
              ),
            ),
            Expanded(
              child: Text(
                lines[i].isEmpty ? ' ' : lines[i],
                style: style,
                softWrap: true,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
