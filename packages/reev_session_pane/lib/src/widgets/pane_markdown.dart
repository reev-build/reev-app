import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'package:flutter_math_fork/flutter_math.dart';

import 'bidi.dart';

const _lri = '\u2066';
const _pdi = '\u2069';

/// Built-in light markdown renderer used when the host passes no
/// markdownBuilder. Handles headings, bold, inline code, links, bare URLs,
/// lists, quotes, fenced code, tables and $ / $$ math. URLs, code and file
/// names are isolated as LTR runs so Arabic paragraphs never scramble them.
/// The full MarkdownView from the markdown track replaces this via
/// SessionPane.markdownBuilder.
Widget paneMarkdown(BuildContext context, String md, bool streaming) =>
    PaneMarkdown(md);

class PaneMarkdown extends StatelessWidget {
  const PaneMarkdown(this.md, {super.key});
  final String md;

  static final _inline = RegExp(
      r'\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\)|(https?://[^\s)]+)|\$([^$\n]+)\$|([\w\-./]+\.(?:md|dart|py|json|yaml|kt|rs|ts|tsx|js|txt))\b');

  List<InlineSpan> _spans(String text, TextStyle base, _C c) {
    final out = <InlineSpan>[];
    var i = 0;
    for (final m in _inline.allMatches(text)) {
      if (m.start > i) out.add(TextSpan(text: text.substring(i, m.start)));
      if (m.group(1) != null) {
        out.add(TextSpan(
            text: m.group(1),
            style: const TextStyle(fontWeight: FontWeight.w700)));
      } else if (m.group(2) != null) {
        out.add(TextSpan(text: '$_lri${m.group(2)}$_pdi', style: c.code));
      } else if (m.group(3) != null) {
        out.add(TextSpan(
            text: '${m.group(3)}',
            style: TextStyle(
                color: c.link,
                decoration: TextDecoration.underline,
                decorationColor: c.link)));
      } else if (m.group(5) != null) {
        out.add(TextSpan(
            text: '$_lri${m.group(5)}$_pdi',
            style: TextStyle(
                color: c.link,
                decoration: TextDecoration.underline,
                decorationColor: c.link)));
      } else if (m.group(6) != null) {
        out.add(WidgetSpan(
            alignment: PlaceholderAlignment.middle,
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: Math.tex(m.group(6)!,
                  textStyle: base.copyWith(fontSize: (base.fontSize ?? 13) + 1),
                  onErrorFallback: (e) => Text(m.group(6)!, style: c.code)),
            )));
      } else if (m.group(7) != null) {
        out.add(TextSpan(text: '$_lri${m.group(7)}$_pdi', style: c.code));
      }
      i = m.end;
    }
    if (i < text.length) out.add(TextSpan(text: text.substring(i)));
    return out;
  }

  Widget _para(String text, _C c, {TextStyle? style, double v = 4}) {
    final st = style ?? TextStyle(fontSize: 13, height: 1.5, color: c.fg);
    final d = firstStrongDirection(
        stripBidi(text.replaceAll(RegExp(r'[`*\[\]()]|https?://\S+'), '')));
    return Padding(
      padding: EdgeInsets.symmetric(vertical: v),
      child: Builder(builder: (ctx) {
        final app = Directionality.of(ctx);
        final dir = d ?? app;
        return SizedBox(
          width: double.infinity,
          child: Text.rich(TextSpan(style: st, children: _spans(text, st, c)),
              textDirection: dir,
              textAlign: dir == app
                  ? TextAlign.start
                  : (dir == TextDirection.ltr
                      ? TextAlign.left
                      : TextAlign.right)),
        );
      }),
    );
  }

  Widget _codeBox(String code, _C c) => Container(
        width: double.infinity,
        margin: const EdgeInsets.symmetric(vertical: 8),
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
            color: c.box, borderRadius: BorderRadius.circular(14)),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Text(code.trimRight(),
              style: c.code.copyWith(fontSize: 12, color: c.fg)),
        ),
      );

  Widget _mathBlock(String tex, _C c) => Padding(
        padding: const EdgeInsets.symmetric(vertical: 8),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Center(
              child: Math.tex(tex,
                  mathStyle: MathStyle.display,
                  textStyle: TextStyle(fontSize: 18, color: c.fg),
                  onErrorFallback: (e) => Text(tex, style: c.code)),
            ),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final rc = context.colors;
    final c = _C(rc.foreground, rc.foregroundSubtle, rc.input, rc.border,
        rc.primary, context.typography.monoBase);
    final out = <Widget>[];
    final lines = md.split('\n');
    var i = 0;
    while (i < lines.length) {
      final line = lines[i];
      if (line.startsWith('```')) {
        final buf = StringBuffer();
        i++;
        while (i < lines.length && !lines[i].startsWith('```')) {
          buf.writeln(lines[i++]);
        }
        i++;
        out.add(_codeBox(buf.toString(), c));
        continue;
      }
      if (line.trim().startsWith(r'$$')) {
        var s = line.trim();
        if (!(s.length > 2 && s.endsWith(r'$$'))) {
          final buf = StringBuffer(s);
          i++;
          while (i < lines.length && !lines[i].trim().endsWith(r'$$')) {
            buf.write(lines[i++]);
          }
          if (i < lines.length) buf.write(lines[i].trim());
          s = buf.toString();
        }
        i++;
        out.add(_mathBlock(s.replaceAll(r'$$', '').trim(), c));
        continue;
      }
      if (line.trim().startsWith('|') &&
          i + 1 < lines.length &&
          RegExp(r'^\s*\|[\s:|-]+\|?\s*$').hasMatch(lines[i + 1])) {
        final rows = <List<String>>[];
        List<String> cells(String l) {
          var t = l.trim();
          if (t.startsWith('|')) t = t.substring(1);
          if (t.endsWith('|')) t = t.substring(0, t.length - 1);
          return t.split('|').map((e) => e.trim()).toList();
        }

        rows.add(cells(line));
        i += 2;
        while (i < lines.length && lines[i].trim().startsWith('|')) {
          rows.add(cells(lines[i++]));
        }
        out.add(_table(rows, c));
        continue;
      }
      i++;
      if (line.trim().isEmpty) continue;
      if (line.startsWith('#')) {
        final lvl =
            line.length - line.replaceFirst(RegExp(r'^#+\s*'), '').length;
        final t = line.replaceFirst(RegExp(r'^#+\s*'), '');
        out.add(_para(t, c,
            v: 6,
            style: TextStyle(
                fontSize: lvl <= 2 ? 16 : 14,
                fontWeight: FontWeight.w700,
                height: 1.4,
                color: c.fg)));
      } else if (RegExp(r'^\s*([-*]|\d+\.)\s+').hasMatch(line)) {
        final m = RegExp(r'^\s*([-*]|\d+\.)\s+(.*)$').firstMatch(line)!;
        final marker =
            RegExp(r'^\d').hasMatch(m.group(1)!) ? m.group(1)! : '\u2022';
        out.add(Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          SizedBox(
              width: 20,
              child: Padding(
                  padding: const EdgeInsets.only(top: 3),
                  child: Text(marker,
                      style:
                          TextStyle(fontSize: 13, height: 1.5, color: c.sub)))),
          Expanded(child: _para(m.group(2)!, c, v: 3)),
        ]));
      } else if (line.startsWith('>')) {
        out.add(Container(
            margin: const EdgeInsets.symmetric(vertical: 6),
            padding: const EdgeInsetsDirectional.only(start: 10),
            decoration: BoxDecoration(
                border: BorderDirectional(
                    start: BorderSide(color: c.line, width: 2))),
            child: _para(line.replaceFirst(RegExp(r'^>\s?'), ''), c,
                v: 0,
                style: TextStyle(fontSize: 13, height: 1.5, color: c.sub))));
      } else {
        out.add(_para(line, c));
      }
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: out);
  }

  Widget _table(List<List<String>> rows, _C c) {
    final n = rows.first.length;
    return Container(
      margin: const EdgeInsets.symmetric(vertical: 8),
      decoration: BoxDecoration(
          border: Border.all(color: c.line),
          borderRadius: BorderRadius.circular(8)),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(7),
        child: Table(
          border: TableBorder(horizontalInside: BorderSide(color: c.line)),
          children: [
            for (var r = 0; r < rows.length; r++)
              TableRow(
                decoration: r == 0 ? BoxDecoration(color: c.box) : null,
                children: [
                  for (var k = 0; k < n; k++)
                    Padding(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 10, vertical: 8),
                      child: _para(k < rows[r].length ? rows[r][k] : '', c,
                          v: 0,
                          style: TextStyle(
                              fontSize: 12.5,
                              height: 1.4,
                              color: c.fg,
                              fontWeight:
                                  r == 0 ? FontWeight.w700 : FontWeight.w400)),
                    ),
                ],
              ),
          ],
        ),
      ),
    );
  }
}

class _C {
  _C(this.fg, this.sub, this.box, this.line, this.link, this.mono);
  final Color fg, sub, box, line, link;
  final TextStyle mono;
  TextStyle get code => mono.copyWith(fontSize: 12, color: fg);
}
