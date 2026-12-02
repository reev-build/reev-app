import 'package:material_ui/material_ui.dart';

import 'reev_bidi.dart';
import 'reev_legible.dart';

/// Mixed Arabic/English text helpers shared by markdown, the session pane and
/// tool cards. Flutter resolves bidi per paragraph (UAX #9); spans do not
/// isolate each other, so the only inline tool is a Unicode isolate.
const lri = '\u2066', rli = '\u2067', fsi = '\u2068', pdi = '\u2069';
const lrm = '\u200E', rlm = '\u200F';
final _bidiControls = RegExp('[\u2066-\u2069\u200E\u200F\u061C]');

/// Removes isolates and direction marks. Use for clipboard, Semantics labels,
/// search, share.
String stripBidiControls(String s) => s.replaceAll(_bidiControls, '');

/// Tokens that always read left to right: URLs, paths, file names, versions,
/// model ids, numbers with units. Never contains Arabic letters.
final ltrIsland = RegExp(
  r'''(https?://[A-Za-z0-9._~:/?#@!$&*+,;=%-]*[A-Za-z0-9_~/#=-]|[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)*\.(?:json|ts|tsx|js|dart|md|py|yaml|toml)(?![A-Za-z0-9_])|[A-Za-z0-9_-]+(?:/[A-Za-z0-9_.-]*[A-Za-z0-9_-])+/?|(?<![A-Za-z0-9.])v\d+(?:\.\d+)+|\b[A-Za-z]+-\d[A-Za-z0-9]*(?:[.-][A-Za-z0-9]+)*|[$€£]?\d+(?:[.,]\d+)*(?: ?(?:%|ms|MB|GB|KB))?(?![A-Za-z0-9]))''',
);

/// Wraps LTR islands in LRI..PDI. Idempotent on already wrapped text.
String isolateLtrTokens(String s) {
  if (s.contains(lri)) return s;
  return s.replaceAllMapped(ltrIsland, (m) => '$lri${m[0]}$pdi');
}

/// Paragraph direction from inline runs: first strong character, skipping
/// code, math, images and checkboxes (kind != 'text').
TextDirection inlineDirection(
  Iterable<({String kind, String text})> runs, {
  TextDirection fallback = TextDirection.ltr,
}) {
  final b = StringBuffer();
  for (final r in runs) {
    if (r.kind == 'text') b.write(r.text);
  }
  return firstStrongDirection(b.toString()) ?? fallback;
}

/// One model-authored string: own first-strong direction (sticky [fallback]
/// when neutral-only), start aligned, LTR islands isolated, one Text.
class BidiText extends StatelessWidget {
  const BidiText(
    this.text, {
    super.key,
    this.style,
    this.maxLines,
    this.overflow,
    this.fallback,
  });
  final String text;
  final TextStyle? style;
  final int? maxLines;
  final TextOverflow? overflow;
  final TextDirection? fallback;

  @override
  Widget build(BuildContext context) {
    final dir =
        firstStrongDirection(text) ?? fallback ?? Directionality.of(context);
    // Isolates only in RTL paragraphs. In an LTR paragraph an LRI..PDI pair
    // is neutral and merges the Arabic runs on both sides, reversing their
    // word order ("Open ملف config.json الآن" must keep logical order).
    final iso = dir == TextDirection.rtl;
    return Directionality(
      textDirection: dir,
      child: Text(
        iso ? isolateLtrTokens(text) : text,
        style: reevSafeStyle(context, style),
        maxLines: maxLines,
        overflow: overflow,
        textAlign: TextAlign.start,
        semanticsLabel: iso ? text : null,
      ),
    );
  }
}
