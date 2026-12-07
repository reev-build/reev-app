import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';
import 'theme.dart';

/// Draws the plan's markdown body. The host passes the same renderer the
/// transcript uses: the original wraps the plan in `<MessageResponse>`
/// (ToolCallBlocks/renderers/switch-mode.tsx:116-126), which is full markdown -
/// tables, fenced blocks, links, numbered lists. With no builder the card falls
/// back to the line loop below, which is what this package's own goldens cover.
typedef PlanMarkdownBuilder = Widget Function(
    BuildContext context, String markdown, bool streaming);

/// switch_mode / exit-plan card (original switch-mode.tsx): header with
/// notepad icon, "Plan" title, plan file label and a copy button; markdown
/// body clipped to 256px with a bottom fade; centered "View full plan" pill.
/// Whole card opens the detail (Enter/Space too); inner buttons do not bubble.
class PlanCard extends StatefulWidget {
  final String markdown;
  final PlanMarkdownBuilder? markdownBuilder;
  final String? planFilePath;
  final VoidCallback? onOpenDetail;
  final ToolStrings l10n;
  const PlanCard({
    super.key,
    required this.markdown,
    this.markdownBuilder,
    this.planFilePath,
    this.onOpenDetail,
    required this.l10n,
  });

  @override
  State<PlanCard> createState() => _PlanCardState();
}

class _PlanCardState extends State<PlanCard> {
  bool _copied = false;

  Future<void> _copy() async {
    await Clipboard.setData(ClipboardData(text: widget.markdown));
    if (mounted) setState(() => _copied = true);
  }

  static String fileLabel(String p) {
    final parts = p.split(RegExp(r'[\\/]')).where((s) => s.isNotEmpty).toList();
    return parts.isEmpty ? p : parts.last;
  }

  /// Minimal markdown: #/##/### headings, "- "/"* " bullets, rest paragraph.
  List<Widget> _lines(ToolCardColors c) {
    final out = <Widget>[];
    for (final raw in widget.markdown.split('\n')) {
      final line = raw.trimRight();
      if (line.isEmpty) {
        out.add(const SizedBox(height: 6));
        continue;
      }
      final h = RegExp(r'^(#{1,6})\s+(.*)$').firstMatch(line);
      if (h != null) {
        out.add(Padding(
            padding: const EdgeInsets.only(top: 4, bottom: 2),
            child: Text.rich(TextSpan(children: _inline(h.group(2)!)),
                style: TextStyle(
                    color: c.foreground,
                    fontWeight: FontWeight.w600,
                    fontSize: 14))));
        continue;
      }
      // A plan is mostly a checklist, and "- [ ] x" used to be drawn as the
      // literal bullet "•  [ ] x".
      final t = RegExp(r'^\s*[-*]\s+\[([ xX])\]\s+(.*)$').firstMatch(line);
      if (t != null) {
        final done = t.group(1)!.toLowerCase() == 'x';
        out.add(Padding(
            padding: const EdgeInsetsDirectional.only(start: 8, top: 2, bottom: 2),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Padding(
                padding: const EdgeInsetsDirectional.only(top: 2, end: 8),
                child: Icon(
                    done
                        ? Icons.check_box_outlined
                        : Icons.check_box_outline_blank,
                    size: 14,
                    color: done ? c.success : c.subtle),
              ),
              Expanded(
                  child: Text.rich(TextSpan(children: _inline(t.group(2)!)),
                      style: TextStyle(
                          color: c.subtle,
                          decoration:
                              done ? TextDecoration.lineThrough : null))),
            ])));
        continue;
      }
      final b = RegExp(r'^\s*[-*]\s+(.*)$').firstMatch(line);
      if (b != null) {
        out.add(Padding(
            padding: const EdgeInsetsDirectional.only(start: 8),
            child: Text.rich(
                TextSpan(children: [
                  TextSpan(text: '•  ', style: TextStyle(color: c.subtle)),
                  ..._inline(b.group(1)!),
                ]),
                style: TextStyle(color: c.subtle))));
        continue;
      }
      out.add(Text.rich(TextSpan(children: _inline(line)),
          style: TextStyle(color: c.subtle)));
    }
    return out;
  }

  /// `code` in the mono face, **bold** in the strong weight. Inline code used
  /// to keep its backticks on screen.
  List<InlineSpan> _inline(String text) {
    final spans = <InlineSpan>[];
    final re = RegExp(r'`([^`]+)`|\*\*([^*]+)\*\*');
    var i = 0;
    for (final m in re.allMatches(text)) {
      if (m.start > i) spans.add(TextSpan(text: text.substring(i, m.start)));
      final code = m.group(1);
      if (code != null) {
        // The bundled mono face is registered under the design package, so the
        // family name alone resolves to nothing and every glyph draws as a box.
        spans.add(TextSpan(
            text: code,
            style: ReevTypography.compact().monoBase.copyWith(fontSize: 13)));
      } else {
        spans.add(TextSpan(
            text: m.group(2),
            style: const TextStyle(fontWeight: FontWeight.w600)));
      }
      i = m.end;
    }
    if (i < text.length) spans.add(TextSpan(text: text.substring(i)));
    return spans;
  }

  /// The plan's body. The host's markdown renderer draws it when the host
  /// passes one; the line loop is the fallback for hosts that pass none (this
  /// package's own goldens run that path).
  Widget _body(ToolCardColors c) =>
      widget.markdownBuilder?.call(context, widget.markdown, false) ??
      Column(
          crossAxisAlignment: CrossAxisAlignment.start, children: _lines(c));

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = widget.l10n;
    final path = widget.planFilePath;
    return Semantics(
      container: true,
      button: widget.onOpenDetail != null,
      label: l.t('plan'),
      child: Focus(
        onKeyEvent: (n, e) {
          if (e is KeyDownEvent &&
              (e.logicalKey == LogicalKeyboardKey.enter ||
                  e.logicalKey == LogicalKeyboardKey.space) &&
              widget.onOpenDetail != null) {
            widget.onOpenDetail!();
            return KeyEventResult.handled;
          }
          return KeyEventResult.ignored;
        },
        child: Semantics(
          button: widget.onOpenDetail != null,
          child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onOpenDetail,
          child: ReevFakeGlass(
            borderRadius: BorderRadius.circular(20),
            padding: EdgeInsets.zero,
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 8, 0),
                child: Row(children: [
                  Icon(Icons.description_outlined, size: 16, color: c.subtle),
                  const SizedBox(width: 8),
                  Text(l.t('plan'),
                      style: TextStyle(color: c.subtle, fontWeight: FontWeight.w500)),
                  if (path != null) ...[
                    const SizedBox(width: 8),
                    Expanded(
                        child: Tooltip(
                            message: path,
                            child: Text(fileLabel(path),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                textDirection: TextDirection.ltr,
                                style: TextStyle(color: c.subtlest, fontSize: 12)))),
                  ] else
                    const Spacer(),
                  Semantics(
                    button: true,
                    label: l.t(_copied ? 'planCopied' : 'planCopy'),
                    child: InkResponse(
                      onTap: _copy,
                      radius: 22,
                      child: SizedBox(
                          width: 44,
                          height: 44,
                          child: Icon(_copied ? Icons.check : Icons.copy,
                              size: 14, color: c.subtle)),
                    ),
                  ),
                ]),
              ),
              // Read-only: nothing can open a detail view, so the plan is not
              // clipped behind a pill that would do nothing. The card sits in
              // a scrolling transcript, which is the scroll it needs.
              if (widget.onOpenDetail == null)
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  child: _body(c),
                )
              else
                Stack(alignment: Alignment.bottomCenter, children: [
                SizedBox(width: double.infinity, child: ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 256),
                  child: ShaderMask(
                    blendMode: BlendMode.dstIn,
                    shaderCallback: (r) => const LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      stops: [0, 0.3, 1],
                      colors: [Color(0xFF000000), Color(0xFF000000), Color(0x00000000)],
                    ).createShader(r),
                    child: ClipRect(
                      child: SingleChildScrollView(
                        physics: const NeverScrollableScrollPhysics(),
                        padding: const EdgeInsets.fromLTRB(16, 0, 16, 56),
                        child: _body(c),
                      ),
                    ),
                  ),
                )),
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: ReevButton(
                      label: l.t('planView'),
                      size: ReevButtonSize.compact,
                      onPressed: widget.onOpenDetail),
                ),
              ]),
            ]),
          ),
        ),
        ),
      ),
    );
  }
}
