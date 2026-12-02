import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../review_notes.dart';
import '../strings.dart';

/// Shows the toast the original shows through `toast(...)`.
void showGitToast(BuildContext context, String message) {
  ReevToaster.show(context, message: message);
}

/// Code-like text (paths, branch names, hashes) is always LTR and isolated so
/// it never reorders inside Arabic UI, but it still sits at the start edge.
class GitCode extends StatelessWidget {
  const GitCode(
    this.text, {
    super.key,
    this.style,
    this.maxLines = 1,
    this.mono = false,
    this.copyText,
  });
  final String text;
  final TextStyle? style;
  final int? maxLines;
  final bool mono;

  /// When set, long-press offers a copy menu with this value.
  final String? copyText;

  @override
  Widget build(BuildContext context) {
    final base = mono
        ? context.typography.monoBase.copyWith(color: context.colors.foreground)
        : context.typography.base.copyWith(color: context.colors.foreground);
    final body = Align(
      alignment: AlignmentDirectional.centerStart,
      widthFactor: 1,
      heightFactor: 1,
      child: Text(
        text,
        textDirection: TextDirection.ltr,
        maxLines: maxLines,
        overflow: maxLines == null ? null : TextOverflow.ellipsis,
        style: base.merge(style),
      ),
    );
    final copy = copyText;
    if (copy == null) return body;
    return GitCopyable(text: copy, child: body);
  }
}

/// `+12 -3` in diff colors. Mono, always LTR (a number cluster).
class GitStats extends StatelessWidget {
  const GitStats({
    super.key,
    required this.added,
    required this.removed,
    required this.strings,
    this.mono = true,
  });
  final int added;
  final int removed;
  final GitStrings strings;
  final bool mono;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final style = mono ? context.typography.monoBase : context.typography.base;
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            '+${strings.number(added)}',
            style: style.copyWith(color: colors.diffAddedText(colors.surface)),
          ),
          const SizedBox(width: 6),
          Text(
            '-${strings.number(removed)}',
            style: style.copyWith(
              color: colors.diffRemovedText(colors.surface),
            ),
          ),
        ],
      ),
    );
  }
}

/// Rounded panel (`rounded-xl bg-background/30`) used inside the dialogs.
class GitPanel extends StatelessWidget {
  const GitPanel({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return DecoratedBox(
      decoration: BoxDecoration(
        color: context.colors.background.withValues(alpha: 0.3),
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: context.colors.border.withValues(alpha: 0.5)),
      ),
      child: child,
    );
  }
}

class GitLabelValueRow extends StatelessWidget {
  const GitLabelValueRow({
    super.key,
    required this.label,
    required this.value,
    this.border = false,
  });
  final String label;
  final Widget value;
  final bool border;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s2,
        vertical: ReevSpacing.s2,
      ),
      decoration: BoxDecoration(
        border: border
            ? Border(
                top: BorderSide(color: colors.border.withValues(alpha: 0.5)),
              )
            : null,
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            label,
            style: t.base.copyWith(
              color: colors.foreground,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(width: ReevSpacing.s4),
          Flexible(child: value),
        ],
      ),
    );
  }
}

/// Dialog surface used by every git dialog: same glass/shadow/border as
/// ReevDialog, but with the original's `max-w-lg rounded-2xl p-0` layout
/// (header padded 24/20, body padded 24).
class GitDialog extends StatelessWidget {
  const GitDialog({
    super.key,
    required this.child,
    this.maxWidth = 512,
    this.height,
  });
  final Widget child;
  final double maxWidth;
  final double? height;

  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final shape = context.shape;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    return Dialog(
      backgroundColor: const Color(0x00000000),
      elevation: 0,
      insetPadding: const EdgeInsets.symmetric(
        horizontal: ReevSpacing.s4,
        vertical: ReevSpacing.s6,
      ),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth),
        child: ReevOutsideShadow(
          radius: shape.x2lRadius,
          shadows: glass.headerShadow,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: highContrast ? glass.headerTintOpaque : glass.surfaceTint,
              borderRadius: shape.x2lRadius,
              border: Border.all(color: glass.surfaceBorder),
            ),
            child: ClipRRect(
              borderRadius: shape.x2lRadius,
              child: height == null
                  ? child
                  : SizedBox(height: height, child: child),
            ),
          ),
        ),
      ),
    );
  }
}

class GitDialogHeader extends StatelessWidget {
  const GitDialogHeader({super.key, required this.title, this.description});
  final String title;
  final String? description;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(
        ReevSpacing.s6,
        ReevSpacing.s5,
        ReevSpacing.s6,
        0,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: Text(
              title,
              style: t.xl.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
          if (description != null) ...[
            const SizedBox(height: 8),
            Text(
              description!,
              style: t.base.copyWith(
                color: colors.foregroundSubtle,
                height: 1.6,
              ),
            ),
          ],
        ],
      ),
    );
  }
}

/// Warning / error strip: `rounded-xl bg-warning/10 text-warning` + icon.
class GitNotice extends StatelessWidget {
  const GitNotice({super.key, required this.message, this.destructive = false});
  final String message;
  final bool destructive;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      liveRegion: true,
      container: true,
      child: ReevBanner(
        kind: destructive ? ReevBannerKind.destructive : ReevBannerKind.warning,
        message: message,
      ),
    );
  }
}

/// Footer button row: cancel (secondary) then confirm (primary).
class GitFooter extends StatelessWidget {
  const GitFooter({super.key, required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s4),
      child: Wrap(
        alignment: WrapAlignment.end,
        spacing: ReevSpacing.s2,
        runSpacing: ReevSpacing.s2,
        children: children,
      ),
    );
  }
}

class GitSpinner extends StatelessWidget {
  const GitSpinner({super.key, this.size = 16});
  final double size;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: size,
      height: size,
      child: MediaQuery.maybeDisableAnimationsOf(context) ?? false
          ? Icon(
              Icons.more_horiz,
              size: size,
              color: context.colors.foregroundSubtle,
            )
          : CircularProgressIndicator(
              strokeWidth: 2,
              color: context.colors.foregroundSubtle,
            ),
    );
  }
}

/// File name + directory (FileDisplayInline with showFilePath).
class GitFileLabel extends StatelessWidget {
  const GitFileLabel({
    super.key,
    required this.path,
    this.showDirectory = true,
    this.bold = false,
  });
  final String path;
  final bool showDirectory;
  final bool bold;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final norm = path.replaceAll('\\', '/');
    final i = norm.lastIndexOf('/');
    final name = i < 0 ? norm : norm.substring(i + 1);
    final dir = i <= 0 ? '' : norm.substring(0, i);
    return Row(
      children: [
        Icon(
          Icons.insert_drive_file_outlined,
          size: 16,
          color: colors.foregroundSubtle,
        ),
        const SizedBox(width: 8),
        // File name: its own island, base direction from the first strong
        // character so an Arabic name keeps its extension attached.
        Flexible(
          flex: 3,
          child: Text(
            name,
            textDirection: gitFirstStrongDirection(
              name,
              fallback: TextDirection.ltr,
            ),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: t.base.copyWith(
              color: colors.foreground,
              fontWeight: bold ? FontWeight.w600 : null,
            ),
          ),
        ),
        if (showDirectory && dir.isNotEmpty) ...[
          const SizedBox(width: 8),
          Flexible(
            flex: 1,
            child: Text(
              dir,
              textDirection: gitFirstStrongDirection(
                dir,
                fallback: TextDirection.ltr,
              ),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.base.copyWith(color: colors.foregroundSubtlest),
            ),
          ),
        ],
      ],
    );
  }
}

final _rtlChar = RegExp(r'[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]');
final _ltrChar = RegExp(r'[A-Za-z\u00C0-\u024F\u0370-\u03FF\u0400-\u04FF]');

/// First-strong rule (UAX #9 P2/P3): direction of the first strong character.
TextDirection gitFirstStrongDirection(
  String text, {
  required TextDirection fallback,
}) {
  for (final r in text.runes) {
    final c = String.fromCharCode(r);
    if (_rtlChar.hasMatch(c)) return TextDirection.rtl;
    if (_ltrChar.hasMatch(c)) return TextDirection.ltr;
  }
  return fallback;
}

/// Text whose base direction follows its first strong character and which is
/// start-aligned in the ambient direction (commit subjects and bodies).
class GitBidiText extends StatelessWidget {
  const GitBidiText(
    this.text, {
    super.key,
    this.style,
    this.maxLines,
    this.overflow,
  });
  final String text;
  final TextStyle? style;
  final int? maxLines;
  final TextOverflow? overflow;
  @override
  Widget build(BuildContext context) {
    final ambient = Directionality.of(context);
    final dir = gitFirstStrongDirection(text, fallback: ambient);
    return Align(
      alignment: AlignmentDirectional.centerStart,
      widthFactor: 1,
      child: Text(
        text,
        textDirection: dir,
        // start of the ambient direction, resolved against the text's own
        // direction so it lands on the ambient start edge.
        textAlign: dir == ambient ? TextAlign.start : TextAlign.end,
        maxLines: maxLines,
        overflow: overflow,
        style: style,
      ),
    );
  }
}

/// Long-press menu for code bits (hashes, paths, diff lines): copy, plus
/// "Add note" when [onAddNote] is set. RTL-safe: showMenu anchors at the
/// global press position and the popup route inherits the app direction
/// (Directionality is not captured from the LTR code isolate).
Future<void> showGitLineMenu(
  BuildContext context, {
  required Offset globalPosition,
  required String copyText,
  VoidCallback? onAddNote,
}) async {
  final strings = GitStrings.of(context);
  final overlay = Overlay.of(context).context.findRenderObject()! as RenderBox;
  final picked = await showMenu<String>(
    context: context,
    position: RelativeRect.fromRect(
      globalPosition & const Size(1, 1),
      Offset.zero & overlay.size,
    ),
    items: [
      PopupMenuItem(value: 'copy', child: Text(strings.t('common.copy'))),
      if (onAddNote != null)
        PopupMenuItem(value: 'note', child: Text(strings.t('git.reviewNote.add'))),
    ],
  );
  if (picked == 'copy') {
    await Clipboard.setData(ClipboardData(text: copyText));
    if (context.mounted) showGitToast(context, strings.t('common.copied'));
  } else if (picked == 'note') {
    onAddNote?.call();
  }
}

class GitCopyable extends StatelessWidget {
  const GitCopyable({
    super.key,
    required this.text,
    required this.child,
    this.onAddNote,
  });
  final String text;
  final Widget child;
  final VoidCallback? onAddNote;

  @override
  Widget build(BuildContext context) {
    return GestureDetector(
      onLongPressStart: (d) => showGitLineMenu(
        context,
        globalPosition: d.globalPosition,
        copyText: text,
        onAddNote: onAddNote,
      ),
      child: child,
    );
  }
}

/// Review-note entry sheet for a diff line: multiline field, save adds to
/// [notes]. Read-only sketch scope: nothing leaves the controller.
Future<void> showGitReviewNoteSheet(
  BuildContext context, {
  required GitReviewNotesController notes,
  required String path,
  int? lineNumber,
  String? lineContent,
}) {
  final strings = GitStrings.of(context);
  final controller = TextEditingController();
  return showReevSheet<void>(
    context: context,
    builder: (ctx) => ReevSheet(
      child: Padding(
        padding: EdgeInsets.only(
          bottom: MediaQuery.viewInsetsOf(ctx).bottom,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              strings.t('git.reviewNote.title'),
              style: ctx.typography.lg.copyWith(color: ctx.colors.foreground),
            ),
            const SizedBox(height: ReevSpacing.s2),
            TextField(
              controller: controller,
              autofocus: true,
              minLines: 2,
              maxLines: 6,
              textDirection: gitFirstStrongDirection(
                controller.text,
                fallback: Directionality.of(ctx),
              ),
              style: ctx.typography.base.copyWith(
                color: ctx.colors.foreground,
              ),
              decoration: InputDecoration(
                hintText: strings.t('git.reviewNote.hint'),
                border: const OutlineInputBorder(),
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
            ReevButton(
              label: strings.t('git.reviewNote.save'),
              onPressed: () {
                final body = controller.text.trim();
                if (body.isNotEmpty) {
                  notes.add(
                    path: path,
                    body: body,
                    lineNumber: lineNumber,
                    lineContent: lineContent,
                  );
                }
                Navigator.of(ctx).pop();
              },
            ),
          ],
        ),
      ),
    ),
  );
}
