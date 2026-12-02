import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';
import 'theme.dart';

/// switch_mode / exit-plan card (original switch-mode.tsx): header with
/// notepad icon, "Plan" title, plan file label and a copy button; markdown
/// body clipped to 256px with a bottom fade; centered "View full plan" pill.
/// Whole card opens the detail (Enter/Space too); inner buttons do not bubble.
class PlanCard extends StatefulWidget {
  final String markdown;
  final String? planFilePath;
  final VoidCallback? onOpenDetail;
  final ToolStrings l10n;
  const PlanCard({
    super.key,
    required this.markdown,
    this.planFilePath,
    this.onOpenDetail,
    this.l10n = const ToolStrings('en'),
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
            child: Text(h.group(2)!,
                style: TextStyle(
                    color: c.foreground, fontWeight: FontWeight.w600, fontSize: 14))));
        continue;
      }
      final b = RegExp(r'^\s*[-*]\s+(.*)$').firstMatch(line);
      if (b != null) {
        out.add(Padding(
            padding: const EdgeInsetsDirectional.only(start: 8),
            child: Text('•  ${b.group(1)}', style: TextStyle(color: c.subtle))));
        continue;
      }
      out.add(Text(line, style: TextStyle(color: c.subtle)));
    }
    return out;
  }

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
                        child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: _lines(c)),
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
