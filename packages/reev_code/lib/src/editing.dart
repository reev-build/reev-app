import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

const _pairs = {'(': ')', '[': ']', '{': '}', '"': '"', "'": "'", '`': '`'};
const _closers = {')', ']', '}', '"', "'", '`'};

/// Auto-indent on Enter, auto-close of brackets/quotes, type-over of an
/// existing closer. Pure: works on (old, new) values so it is testable
/// without a widget. No autocorrect lives here; the editor turns that off.
class CodeEditingFormatter extends TextInputFormatter {
  const CodeEditingFormatter({this.indent = '  '});
  final String indent;

  @override
  TextEditingValue formatEditUpdate(
    TextEditingValue oldValue,
    TextEditingValue newValue,
  ) {
    final sel = newValue.selection;
    if (!sel.isValid || !sel.isCollapsed) return newValue;
    final grew = newValue.text.length - oldValue.text.length;
    if (grew != 1 || !oldValue.selection.isCollapsed) return newValue;
    final pos = sel.baseOffset;
    final typed = newValue.text[pos - 1];
    final before = newValue.text.substring(0, pos - 1);
    final after = newValue.text.substring(pos);

    if (typed == '\n') return _enter(before, after);

    // Type-over: typing a closer right before the same closer moves past it.
    if (_closers.contains(typed) &&
        after.startsWith(typed) &&
        _isTypeOver(typed, before)) {
      return TextEditingValue(
        text: before + after,
        selection: TextSelection.collapsed(offset: pos),
      );
    }

    final closer = _pairs[typed];
    if (closer != null && _canAutoClose(typed, before, after)) {
      return TextEditingValue(
        text: '$before$typed$closer$after',
        selection: TextSelection.collapsed(offset: pos),
      );
    }
    return newValue;
  }

  bool _isTypeOver(String typed, String before) {
    // Quote chars type over only when balanced so far on this line.
    if (_pairs[typed] != typed) return true;
    final line = before.substring(before.lastIndexOf('\n') + 1);
    return typed.allMatches(line).length.isOdd;
  }

  bool _canAutoClose(String typed, String before, String after) {
    final next = after.isEmpty ? '' : after[0];
    final nextOk =
        next.isEmpty ||
        next == '\n' ||
        next == ' ' ||
        _closers.contains(next) ||
        next == ',' ||
        next == ';';
    if (!nextOk) return false;
    if (_pairs[typed] == typed) {
      final prev = before.isEmpty ? '' : before[before.length - 1];
      // Do not pair a quote that follows a word char (apostrophe, 5').
      if (RegExp(r'\w').hasMatch(prev)) return false;
      final line = before.substring(before.lastIndexOf('\n') + 1);
      if (typed.allMatches(line).length.isOdd) return false;
    }
    return true;
  }

  TextEditingValue _enter(String before, String after) {
    final lineStart = before.lastIndexOf('\n') + 1;
    final prevLine = before.substring(lineStart);
    final lead = RegExp(r'^[ \t]*').stringMatch(prevLine) ?? '';
    final trimmed = prevLine.trimRight();
    final opens =
        trimmed.isNotEmpty && '([{:'.contains(trimmed[trimmed.length - 1]);
    final nextCloses = after.isNotEmpty && ')]}'.contains(after[0]);
    final extra = opens ? indent : '';
    if (opens && nextCloses && trimmed[trimmed.length - 1] != ':') {
      final text = '$before\n$lead$extra\n$lead$after';
      return TextEditingValue(
        text: text,
        selection: TextSelection.collapsed(
          offset: before.length + 1 + lead.length + extra.length,
        ),
      );
    }
    final text = '$before\n$lead$extra$after';
    return TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(
        offset: before.length + 1 + lead.length + extra.length,
      ),
    );
  }
}

/// Symbol-bar keys.
enum CodeSymbol {
  tab,
  esc,
  left,
  right,
  up,
  down,
  paren,
  bracket,
  brace,
  quote,
  dquote,
  slash,
  undo,
  redo,
}

/// Editor controller: text + selection + a small undo/redo history.
class CodeEditorController extends TextEditingController {
  CodeEditorController({super.text, this.indent = '  '}) {
    _history.add(value);
  }
  final String indent;
  final List<TextEditingValue> _history = [];
  int _cursor = 0;
  bool _applying = false;

  bool get canUndo => _cursor > 0;
  bool get canRedo => _cursor < _history.length - 1;

  /// Call after user edits settle (the editor calls it on every change).
  void record() {
    if (_applying) return;
    if (_history[_cursor].text == text) return;
    _history.removeRange(_cursor + 1, _history.length);
    _history.add(value);
    if (_history.length > 200) _history.removeAt(0);
    _cursor = _history.length - 1;
  }

  void undo() {
    if (!canUndo) return;
    _applying = true;
    _cursor--;
    value = _history[_cursor];
    _applying = false;
  }

  void redo() {
    if (!canRedo) return;
    _applying = true;
    _cursor++;
    value = _history[_cursor];
    _applying = false;
  }

  void _insert(String s, {int caretBack = 0}) {
    final sel = selection.isValid
        ? selection
        : TextSelection.collapsed(offset: text.length);
    final a = sel.start, b = sel.end;
    final inserted = text.replaceRange(a, b, s);
    value = TextEditingValue(
      text: inserted,
      selection: TextSelection.collapsed(offset: a + s.length - caretBack),
    );
    record();
  }

  int _lineStart(int o) => o <= 0 ? 0 : text.lastIndexOf('\n', o - 1) + 1;

  void _move(int delta, {bool vertical = false}) {
    final off = selection.isValid ? selection.extentOffset : text.length;
    int to;
    if (!vertical) {
      to = (off + delta).clamp(0, text.length);
    } else if (delta < 0) {
      final s = _lineStart(off);
      if (s == 0) {
        to = 0;
      } else {
        final prevEnd = s - 1;
        final ps = _lineStart(prevEnd);
        to = (ps + (off - s)).clamp(ps, prevEnd);
      }
    } else {
      final nl = text.indexOf('\n', off);
      if (nl < 0) {
        to = text.length;
      } else {
        final ns = nl + 1;
        final ne = text.indexOf('\n', ns);
        to = (ns + (off - _lineStart(off))).clamp(
          ns,
          ne < 0 ? text.length : ne,
        );
      }
    }
    selection = TextSelection.collapsed(offset: to);
  }

  /// Applies a symbol-bar key. Tab inserts one indent unit; selecting several
  /// lines indents each of them.
  void apply(CodeSymbol s) {
    switch (s) {
      case CodeSymbol.tab:
        if (selection.isValid &&
            !selection.isCollapsed &&
            text.substring(selection.start, selection.end).contains('\n')) {
          final start = text.lastIndexOf('\n', selection.start - 1) + 1;
          final block = text.substring(start, selection.end);
          final ind = block.split('\n').map((l) => '$indent$l').join('\n');
          value = TextEditingValue(
            text: text.replaceRange(start, selection.end, ind),
            selection: TextSelection(
              baseOffset: selection.start + indent.length,
              extentOffset: start + ind.length,
            ),
          );
          record();
        } else {
          _insert(indent);
        }
      case CodeSymbol.esc:
        if (selection.isValid) {
          selection = TextSelection.collapsed(offset: selection.extentOffset);
        }
      case CodeSymbol.left:
        _move(-1);
      case CodeSymbol.right:
        _move(1);
      case CodeSymbol.up:
        _move(-1, vertical: true);
      case CodeSymbol.down:
        _move(1, vertical: true);
      case CodeSymbol.paren:
        _insert('()', caretBack: 1);
      case CodeSymbol.bracket:
        _insert('[]', caretBack: 1);
      case CodeSymbol.brace:
        _insert('{}', caretBack: 1);
      case CodeSymbol.quote:
        _insert("''", caretBack: 1);
      case CodeSymbol.dquote:
        _insert('""', caretBack: 1);
      case CodeSymbol.slash:
        _insert('/');
      case CodeSymbol.undo:
        undo();
      case CodeSymbol.redo:
        redo();
    }
  }
}
