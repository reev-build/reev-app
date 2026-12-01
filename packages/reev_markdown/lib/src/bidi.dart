import 'package:flutter/painting.dart';

// Shared mixed-text helpers live in reev_design (one implementation for
// markdown, session pane and tool cards).
export 'package:reev_design/reev_design.dart'
    show
        lri,
        rli,
        fsi,
        pdi,
        lrm,
        rlm,
        stripBidiControls,
        ltrIsland,
        isolateLtrTokens,
        inlineDirection,
        BidiText;
import 'package:reev_design/reev_design.dart' show lri, pdi;

bool _isRtlCodePoint(int c) =>
    (c >= 0x0590 && c <= 0x08FF) ||
    (c >= 0xFB1D && c <= 0xFDFF) ||
    (c >= 0xFE70 && c <= 0xFEFF) ||
    (c >= 0x10800 && c <= 0x10FFF) ||
    (c >= 0x1EE00 && c <= 0x1EEFF);

bool _isStrongLtr(int c) =>
    (c >= 0x41 && c <= 0x5A) ||
    (c >= 0x61 && c <= 0x7A) ||
    (c >= 0xC0 && c <= 0x24F) ||
    (c >= 0x370 && c <= 0x58F) ||
    (c >= 0x900 && c <= 0x1FFF) ||
    (c >= 0x3040 && c <= 0xD7FF);

/// First-strong-character direction (UAX #9 P2/P3). [fallback] when neutral.
TextDirection firstStrongDirection(
  String text, {
  TextDirection fallback = TextDirection.ltr,
}) {
  for (final c in text.runes) {
    if (_isRtlCodePoint(c)) return TextDirection.rtl;
    if (_isStrongLtr(c)) return TextDirection.ltr;
  }
  return fallback;
}

bool containsRtl(String text) => text.runes.any(_isRtlCodePoint);

/// Wrap an inherently-LTR run (inline code, path, formula) in LRI..PDI so
/// neighbouring punctuation in an RTL paragraph does not jump.
String isolateLtr(String s) => '$lri$s$pdi';

/// Table-cell direction, ported from the original `isRtlText`
/// (markdown-table.tsx): RTL letters (Hebrew/Arabic blocks) strictly more
/// numerous than A-Za-z => RTL. A tie, including neutral-only text, is LTR.
/// Paragraphs use [firstStrongDirection] instead (the original relies on
/// CSS `unicode-bidi: plaintext` there); this rule is for table cells only.
bool isRtlText(String text) {
  var rtl = 0, ltr = 0;
  for (final c in text.runes) {
    if ((c >= 0x0590 && c <= 0x06FF) ||
        (c >= 0x0750 && c <= 0x077F) ||
        (c >= 0x08A0 && c <= 0x08FF) ||
        (c >= 0xFB1D && c <= 0xFDFF) ||
        (c >= 0xFE70 && c <= 0xFEFF)) {
      rtl++;
    } else if ((c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A)) {
      ltr++;
    }
  }
  return rtl > ltr;
}

/// Direction of a text run for streaming: null when it has no strong char.
TextDirection? firstStrongOrNull(String text) {
  for (final c in text.runes) {
    if (_isRtlCodePoint(c)) return TextDirection.rtl;
    if (_isStrongLtr(c)) return TextDirection.ltr;
  }
  return null;
}

TextDirection tableCellDirection(String text) =>
    isRtlText(text) ? TextDirection.rtl : TextDirection.ltr;

const _wj = '\u2060';
final _barePath = RegExp(r'(?<![\w/:.\\-])(?:\.{0,2}/)?[\w.-]+(?:/[\w.-]+)+');

/// Keeps bare paths in prose (src/app/main.dart) on one line (word joiners
/// around '/') and, in an RTL paragraph, isolated as an LTR run, the same
/// treatment inline code gets.
String protectPaths(String text, {required bool rtl}) {
  // LTR paragraphs are left untouched: no invisible characters in copied text.
  if (!rtl || !text.contains('/')) return text;
  return text.replaceAllMapped(_barePath, (m) {
    final p = m[0]!;
    if (p.length < 3 || RegExp(r'^\d+(/\d+)+$').hasMatch(p)) return p;
    final joined = p.replaceAll('/', '$_wj/$_wj');
    return isolateLtr(joined);
  });
}
