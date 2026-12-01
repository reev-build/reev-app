import 'package:material_ui/material_ui.dart';

/// Minimal ANSI/SGR terminal text model: enough for shell scrollback (SGR
/// colors/bold, CR overwrite, backspace); every other escape is stripped.
/// Pure Dart logic lives here so it is unit-testable without widgets.

class AnsiStyle {
  const AnsiStyle({this.fg, this.bg, this.bold = false});
  final Color? fg;
  final Color? bg;
  final bool bold;

  static const normal = AnsiStyle();

  AnsiStyle merge(AnsiStyle o) => AnsiStyle(
        fg: o.fg ?? fg,
        bg: o.bg ?? bg,
        bold: o.bold || bold,
      );

  @override
  bool operator ==(Object other) =>
      other is AnsiStyle && other.fg == fg && other.bg == bg && other.bold == bold;

  @override
  int get hashCode => Object.hash(fg, bg, bold);
}

class AnsiSpan {
  const AnsiSpan(this.text, this.style);
  final String text;
  final AnsiStyle style;
}

const _base16 = <Color>[
  Color(0xFF000000), Color(0xFFCD3131), Color(0xFF0DBC79), Color(0xFFE5E510),
  Color(0xFF2472C8), Color(0xFFBC3FBC), Color(0xFF11A8CD), Color(0xFFE5E5E5),
  Color(0xFF666666), Color(0xFFF14C4C), Color(0xFF23D18B), Color(0xFFF5F543),
  Color(0xFF3B8EEA), Color(0xFFD670D6), Color(0xFF29B8DB), Color(0xFFFFFFFF),
];

Color _xterm256(int n) {
  if (n < 16) return _base16[n];
  if (n < 232) {
    final i = n - 16;
    final r = i ~/ 36, g = (i % 36) ~/ 6, b = i % 6;
    int v(int c) => c == 0 ? 0 : 55 + 40 * c;
    return Color.fromARGB(255, v(r), v(g), v(b));
  }
  final g = 8 + 10 * (n - 232);
  return Color.fromARGB(255, g, g, g);
}

/// Applies one SGR parameter list (e.g. `1;31`) to [s].
AnsiStyle applySgr(AnsiStyle s, List<int> codes) {
  var cur = s;
  var i = 0;
  while (i < codes.length) {
    final c = codes[i];
    if (c == 0) {
      cur = AnsiStyle.normal;
    } else if (c == 1) {
      cur = AnsiStyle(fg: cur.fg, bg: cur.bg, bold: true);
    } else if (c == 22) {
      cur = AnsiStyle(fg: cur.fg, bg: cur.bg);
    } else if (c >= 30 && c <= 37) {
      cur = AnsiStyle(fg: _base16[c - 30], bg: cur.bg, bold: cur.bold);
    } else if (c >= 90 && c <= 97) {
      cur = AnsiStyle(fg: _base16[c - 90 + 8], bg: cur.bg, bold: cur.bold);
    } else if (c == 39) {
      cur = AnsiStyle(bg: cur.bg, bold: cur.bold);
    } else if (c >= 40 && c <= 47) {
      cur = AnsiStyle(fg: cur.fg, bg: _base16[c - 40], bold: cur.bold);
    } else if (c >= 100 && c <= 107) {
      cur = AnsiStyle(fg: cur.fg, bg: _base16[c - 100 + 8], bold: cur.bold);
    } else if (c == 49) {
      cur = AnsiStyle(fg: cur.fg, bold: cur.bold);
    } else if ((c == 38 || c == 48) && i + 2 < codes.length && codes[i + 1] == 5) {
      final col = _xterm256(codes[i + 2]);
      cur = c == 38
          ? AnsiStyle(fg: col, bg: cur.bg, bold: cur.bold)
          : AnsiStyle(fg: cur.fg, bg: col, bold: cur.bold);
      i += 2;
    } else if ((c == 38 || c == 48) && i + 4 < codes.length && codes[i + 1] == 2) {
      final col = Color.fromARGB(255, codes[i + 2], codes[i + 3], codes[i + 4]);
      cur = c == 38
          ? AnsiStyle(fg: col, bg: cur.bg, bold: cur.bold)
          : AnsiStyle(fg: cur.fg, bg: col, bold: cur.bold);
      i += 4;
    }
    i++;
  }
  return cur;
}

/// Incremental decoder: feed raw pty chunks, read styled lines.
/// Handles `\n`, `\r` (overwrite current line) and `\b` (erase one cell).
class AnsiScrollback {
  AnsiScrollback({this.maxLines = 2000});
  final int maxLines;

  final List<List<AnsiSpan>> _lines = [[]];
  AnsiStyle _style = AnsiStyle.normal;
  int _col = 0; // logical cursor cell in the current line
  String _carry = ''; // escape sequence split across chunks

  /// Read-only view; each entry is one visual line of styled spans.
  List<List<AnsiSpan>> get lines => List.unmodifiable(_lines);

  void write(String chunk) {
    final s = _carry + chunk;
    _carry = '';
    var i = 0;
    final plain = StringBuffer();
    void flush() {
      if (plain.isEmpty) return;
      _writePlain(plain.toString());
      plain.clear();
    }

    while (i < s.length) {
      final ch = s[i];
      if (ch == '\x1b') {
        flush(); // pending text keeps the style it was written under
        final parsed = _parseEscape(s, i);
        if (parsed == null) {
          // Incomplete escape at the end: keep for the next chunk.
          _carry = s.substring(i);
          break;
        }
        i = parsed;
        continue;
      }
      if (ch == '\n') {
        flush();
        _newline();
      } else if (ch == '\r') {
        flush();
        _col = 0;
      } else if (ch == '\x08') {
        flush();
        if (_col > 0) _col--;
        _eraseFrom(_col);
      } else if (ch == '\x07') {
        flush(); // bell: ignore
      } else {
        plain.write(ch);
      }
      i++;
    }
    flush();
    if (_lines.length > maxLines) {
      _lines.removeRange(0, _lines.length - maxLines);
    }
  }

  /// Returns the index just past the escape, or null when incomplete.
  int? _parseEscape(String s, int i) {
    if (i + 1 >= s.length) return null;
    final kind = s[i + 1];
    if (kind == '[') {
      // CSI: params + final byte 0x40-0x7E
      var j = i + 2;
      while (j < s.length) {
        final cu = s.codeUnitAt(j);
        if (cu >= 0x40 && cu <= 0x7E) {
          final body = s.substring(i + 2, j);
          if (s[j] == 'm') {
            final codes = body.isEmpty
                ? <int>[0]
                : [for (final p in body.split(';')) int.tryParse(p) ?? 0];
            _style = applySgr(_style, codes);
          }
          return j + 1;
        }
        if (cu < 0x30 || cu > 0x3F) return j + 1; // malformed: drop
        j++;
      }
      return null;
    }
    if (kind == ']') {
      // OSC: ends at BEL or ESC backslash
      var j = i + 2;
      while (j < s.length) {
        if (s[j] == '\x07') return j + 1;
        if (s[j] == '\x1b' && j + 1 < s.length && s[j + 1] == '\\') return j + 2;
        j++;
      }
      return null;
    }
    // Two-byte escape (ESC + one char): drop.
    return i + 2;
  }

  void _newline() {
    _lines.add([]);
    _col = 0;
  }

  void _eraseFrom(int col) {
    final line = _lines.last;
    var cell = 0;
    for (var k = 0; k < line.length; k++) {
      final len = line[k].text.length;
      if (cell + len > col) {
        final keep = col - cell;
        line[k] = AnsiSpan(line[k].text.substring(0, keep), line[k].style);
        line.removeRange(k + 1, line.length);
        return;
      }
      cell += len;
    }
  }

  void _writePlain(String text) {
    final line = _lines.last;
    var cell = 0;
    for (final sp in line) {
      cell += sp.text.length;
    }
    if (_col < cell) _eraseFrom(_col);
    if (line.isNotEmpty && line.last.style == _style) {
      line[line.length - 1] = AnsiSpan(line.last.text + text, _style);
    } else {
      line.add(AnsiSpan(text, _style));
    }
    _col += text.length;
  }
}
