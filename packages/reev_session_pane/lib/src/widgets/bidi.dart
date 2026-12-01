import 'package:flutter/widgets.dart';

/// First-strong direction of model/user text (RTL audit A1). Null when the
/// string has no strong character (then the app direction applies).
TextDirection? firstStrongDirection(String s) {
  for (final r in s.runes) {
    if ((r >= 0x41 && r <= 0x5A) || (r >= 0x61 && r <= 0x7A) || (r >= 0xC0 && r <= 0x24F)) {
      return TextDirection.ltr;
    }
    if ((r >= 0x590 && r <= 0x8FF) || (r >= 0xFB1D && r <= 0xFDFF) || (r >= 0xFE70 && r <= 0xFEFF)) {
      return TextDirection.rtl;
    }
  }
  return null;
}

/// Removes bidi control characters (for Semantics labels and copied text).
String stripBidi(String s) =>
    s.replaceAll(RegExp('[\u200E\u200F\u202A-\u202E\u2066-\u2069]'), '');

/// Text whose direction follows its own content, aligned to the app's start.
class AutoDirText extends StatelessWidget {
  const AutoDirText(this.text, {super.key, this.style, this.maxLines});
  final String text;
  final TextStyle? style;
  final int? maxLines;
  @override
  Widget build(BuildContext context) {
    final app = Directionality.of(context);
    final d = firstStrongDirection(text) ?? app;
    return Text(text,
        style: style,
        maxLines: maxLines,
        textDirection: d,
        textAlign: d == app ? TextAlign.start : (d == TextDirection.ltr ? TextAlign.left : TextAlign.right));
  }
}

/// Fixed LTR island (numerals, timestamps, tool identifiers, paths).
class LtrIsland extends StatelessWidget {
  const LtrIsland({super.key, required this.child});
  final Widget child;
  @override
  Widget build(BuildContext context) => Directionality(textDirection: TextDirection.ltr, child: child);
}
