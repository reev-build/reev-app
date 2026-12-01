import 'prepass.dart';

enum BlockKind {
  paragraph,
  heading,
  fence,
  math,
  list,
  quote,
  table,
  rule,
  blank,
}

class RawBlock {
  RawBlock(
    this.kind,
    this.src, {
    required this.closed,
    this.fenceLang = '',
    this.fenceMarker = '',
  });
  final BlockKind kind;
  final String src;

  /// false only for a fence / `$$` block whose terminator has not arrived.
  final bool closed;
  final String fenceLang;
  final String fenceMarker;
}

final _atx = RegExp(r'^ {0,3}#{1,6}(\s|$)');
final _rule = RegExp(r'^ {0,3}([-*_])(\s*\1){2,}\s*$');
final _listItem = RegExp(r'^\s*(?:[-*+]|\d{1,9}[.)])\s+');
final _tableDelim = RegExp(
  r'^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$',
);

/// Splits markdown into top-level blocks with a line scanner that knows
/// fences (``` / ~~~, >=3, closed only by same char and >= length), `$$`
/// math blocks, blank-line separation, ATX headings, tables and list
/// continuation across blank lines.
List<RawBlock> splitBlocks(String text) {
  final blocks = <RawBlock>[];
  final lines = text.split('\n');
  final cur = <String>[];
  var pendingBlank = 0;

  BlockKind classify(List<String> ls) {
    final first = ls.first;
    if (_atx.hasMatch(first)) return BlockKind.heading;
    if (ls.length == 1 && _rule.hasMatch(first) && !_listItem.hasMatch(first))
      return BlockKind.rule;
    if (_listItem.hasMatch(first)) return BlockKind.list;
    if (first.trimLeft().startsWith('>')) return BlockKind.quote;
    if (ls.length >= 2 &&
        first.contains('|') &&
        _tableDelim.hasMatch(ls[1]) &&
        ls[1].contains('-')) {
      return BlockKind.table;
    }
    return BlockKind.paragraph;
  }

  void flush() {
    if (cur.isEmpty) return;
    blocks.add(RawBlock(classify(cur), cur.join('\n'), closed: true));
    cur.clear();
  }

  var i = 0;
  while (i < lines.length) {
    final line = lines[i];
    final fence = markdownFence(line);
    final isLast = i == lines.length - 1;
    final t = line.trim();

    if (fence != null &&
        (fence.marker != '`' ||
            !line.replaceFirst(RegExp(r'^ {0,3}`+'), '').contains('`'))) {
      flush();
      pendingBlank = 0;
      final info = line.replaceFirst(RegExp(r'^ {0,3}[`~]+'), '').trim();
      final body = <String>[];
      var closed = false;
      var j = i + 1;
      for (; j < lines.length; j++) {
        final f = markdownFence(lines[j]);
        if (f != null &&
            f.marker == fence.marker &&
            f.length >= fence.length &&
            lines[j].replaceFirst(RegExp(r'^ {0,3}[`~]+'), '').trim().isEmpty) {
          closed = true;
          break;
        }
        body.add(lines[j]);
      }
      blocks.add(
        RawBlock(
          BlockKind.fence,
          body.join('\n'),
          closed: closed,
          fenceLang: info.split(RegExp(r'\s+')).first,
          fenceMarker: fence.marker * fence.length,
        ),
      );
      i = closed ? j + 1 : lines.length;
      continue;
    }

    if (t.startsWith(r'$$')) {
      flush();
      pendingBlank = 0;
      final rest = t.substring(2);
      if (rest.endsWith(r'$$') && rest.length >= 2) {
        blocks.add(
          RawBlock(
            BlockKind.math,
            rest.substring(0, rest.length - 2).trim(),
            closed: true,
          ),
        );
        i++;
        continue;
      }
      final body = <String>[if (rest.isNotEmpty) rest];
      var closed = false;
      var j = i + 1;
      for (; j < lines.length; j++) {
        final lt = lines[j].trim();
        if (lt.endsWith(r'$$')) {
          final head = lt.substring(0, lt.length - 2);
          if (head.isNotEmpty) body.add(head);
          closed = true;
          break;
        }
        body.add(lines[j]);
      }
      blocks.add(
        RawBlock(BlockKind.math, body.join('\n').trim(), closed: closed),
      );
      i = closed ? j + 1 : lines.length;
      continue;
    }

    if (t.isEmpty) {
      if (cur.isNotEmpty) pendingBlank++;
      i++;
      // trailing blank at end of text closes nothing special
      if (isLast) {
        flush();
      }
      continue;
    }

    // after blank lines: list continuation?
    if (pendingBlank > 0) {
      final inList = cur.isNotEmpty && _listItem.hasMatch(cur.first);
      final continues =
          inList &&
          (_listItem.hasMatch(line) || RegExp(r'^( {2,}|\t)').hasMatch(line));
      if (continues) {
        cur.addAll(List.filled(pendingBlank, ''));
      } else {
        flush();
      }
      pendingBlank = 0;
    }

    if (_atx.hasMatch(line)) {
      flush();
      cur.add(line);
      flush();
      i++;
      continue;
    }
    cur.add(line);
    i++;
  }
  flush();
  return blocks;
}
