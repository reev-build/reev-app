import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/ansi.dart';

void main() {
  group('applySgr', () {
    test('colors, bright colors, bold and reset', () {
      var s = applySgr(AnsiStyle.normal, const [31]);
      expect(s.fg, const Color(0xFFCD3131));
      s = applySgr(s, const [1]);
      expect(s.bold, isTrue);
      expect(s.fg, const Color(0xFFCD3131)); // bold keeps the color
      s = applySgr(s, const [91]);
      expect(s.fg, const Color(0xFFF14C4C));
      s = applySgr(s, const [0]);
      expect(s, AnsiStyle.normal);
    });

    test('256-color and truecolor', () {
      final s = applySgr(AnsiStyle.normal, const [38, 5, 196]);
      expect(s.fg, const Color.fromARGB(255, 255, 0, 0));
      final t = applySgr(AnsiStyle.normal, const [48, 2, 1, 2, 3]);
      expect(t.bg, const Color.fromARGB(255, 1, 2, 3));
    });

    test('default fg/bg restore', () {
      var s = applySgr(AnsiStyle.normal, const [31, 44]);
      s = applySgr(s, const [39]);
      expect(s.fg, isNull);
      expect(s.bg, const Color(0xFF2472C8));
      s = applySgr(s, const [49]);
      expect(s.bg, isNull);
    });
  });

  group('AnsiScrollback', () {
    test('plain text with newlines becomes lines', () {
      final b = AnsiScrollback();
      b.write('one\ntwo\nthree');
      expect(b.lines.length, 3);
      expect(b.lines[0].single.text, 'one');
      expect(b.lines[2].single.text, 'three');
    });

    test('SGR colors split spans mid-line', () {
      final b = AnsiScrollback();
      b.write('a \x1b[31mred\x1b[0m plain');
      final spans = b.lines.single;
      expect(spans.map((s) => s.text), ['a ', 'red', ' plain']);
      expect(spans[1].style.fg, const Color(0xFFCD3131));
      expect(spans[2].style, AnsiStyle.normal);
    });

    test('carriage return overwrites the current line', () {
      final b = AnsiScrollback();
      b.write('downloading 10%\rdownloading 90%');
      expect(b.lines.single.map((s) => s.text).join(), 'downloading 90%');
    });

    test('backspace erases one cell', () {
      final b = AnsiScrollback();
      b.write('abc\x08\x08d');
      expect(b.lines.single.map((s) => s.text).join(), 'ad');
    });

    test('unknown escapes and OSC are stripped', () {
      final b = AnsiScrollback();
      b.write('\x1b]0;window title\x07hi\x1b[2J\x1b[H!');
      expect(b.lines.single.map((s) => s.text).join(), 'hi!');
    });

    test('an escape split across chunks survives', () {
      final b = AnsiScrollback();
      b.write('a\x1b[3');
      b.write('2mb');
      final spans = b.lines.single;
      expect(spans.map((s) => s.text).join(), 'ab');
      expect(spans.last.style.fg, const Color(0xFF0DBC79));
    });

    test('scrollback is capped at maxLines', () {
      final b = AnsiScrollback(maxLines: 10);
      for (var i = 0; i < 25; i++) {
        b.write('line $i\n');
      }
      expect(b.lines.length, lessThanOrEqualTo(10));
      expect(b.lines.first.map((s) => s.text).join(), contains('16'));
    });
  });
}
