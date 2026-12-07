import 'package:flutter/widgets.dart';
// One implementation, in reev_design (skips weak Arabic digits and marks).
import 'package:reev_design/reev_design.dart' show firstStrongDirection;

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
        textAlign: d == app
            ? TextAlign.start
            : (d == TextDirection.ltr ? TextAlign.left : TextAlign.right));
  }
}

/// Fixed LTR island (numerals, timestamps, tool identifiers, paths).
class LtrIsland extends StatelessWidget {
  const LtrIsland({super.key, required this.child});
  final Widget child;
  @override
  Widget build(BuildContext context) =>
      Directionality(textDirection: TextDirection.ltr, child: child);
}
