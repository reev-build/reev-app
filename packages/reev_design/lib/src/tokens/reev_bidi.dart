import 'package:material_ui/material_ui.dart';

/// Bidi and digit rules shared by every widget (RTL checklist rules 2-6).

/// The original app's content heuristic (`isRtlText`): RTL when the count of
/// Hebrew/Arabic-block characters is strictly greater than the count of
/// Latin letters. Ties are LTR. Used for per-cell table direction.
bool isRtlText(String text) {
  var rtl = 0;
  var latin = 0;
  for (final r in text.runes) {
    if ((r >= 0x0590 && r <= 0x05FF) ||
        (r >= 0x0600 && r <= 0x06FF) ||
        (r >= 0x0750 && r <= 0x077F) ||
        (r >= 0x08A0 && r <= 0x08FF) ||
        (r >= 0xFB1D && r <= 0xFDFF) ||
        (r >= 0xFE70 && r <= 0xFEFF)) {
      rtl++;
    } else if ((r >= 0x41 && r <= 0x5A) || (r >= 0x61 && r <= 0x7A)) {
      latin++;
    }
  }
  return rtl > latin;
}

/// Direction of the first strong character (per-paragraph "plaintext"
/// direction), or null when the text has no strong character.
TextDirection? firstStrongDirection(String text) {
  for (final r in text.runes) {
    if ((r >= 0x41 && r <= 0x5A) ||
        (r >= 0x61 && r <= 0x7A) ||
        (r >= 0xC0 && r <= 0x24F)) {
      return TextDirection.ltr;
    }
    if ((r >= 0x0590 && r <= 0x08FF) ||
        (r >= 0xFB1D && r <= 0xFDFF) ||
        (r >= 0xFE70 && r <= 0xFEFF)) {
      return TextDirection.rtl;
    }
  }
  return null;
}

/// Wraps dynamic [text] (file name, branch, project) in FSI...PDI so it
/// cannot reorder the punctuation of the surrounding localized template.
String bidiIsolate(String text) => '\u2068$text\u2069';

/// Forces left-to-right runs inside an RTL UI (LRI...PDI) for tokens such as
/// "+3", versions and timestamps.
String ltrIsolate(String text) => '\u2066$text\u2069';

/// Global digit switch (RTL rule 6): ONE place decides Western 0-9 vs
/// Arabic-Indic. Default Western. Set once at app start, applies to all
/// formatting done through [ReevDigits.format].
abstract final class ReevDigits {
  static bool arabicIndic = false;

  static const _indic = '٠١٢٣٤٥٦٧٨٩';

  /// Converts the ASCII digits in [input] per the global switch.
  static String format(Object input) {
    final s = input.toString();
    if (!arabicIndic) return s;
    final b = StringBuffer();
    for (final r in s.runes) {
      b.write(
        r >= 0x30 && r <= 0x39 ? _indic[r - 0x30] : String.fromCharCode(r),
      );
    }
    return b.toString();
  }
}

/// Always-LTR island (code, paths, URLs, commands, hashes, model ids). In an
/// RTL UI the island still sits at the start edge, text runs left-to-right.
class ReevIsland extends StatelessWidget {
  const ReevIsland({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Align(
      alignment: AlignmentDirectional.centerStart,
      widthFactor: 1,
      heightFactor: 1,
      child: Directionality(textDirection: TextDirection.ltr, child: child),
    );
  }
}

/// Text whose direction follows its OWN first strong character (the original
/// markdown `unicode-bidi: plaintext`): an Arabic paragraph in an LTR app is
/// right-aligned, a Latin one in an RTL app is left-aligned.
class ReevAutoText extends StatelessWidget {
  const ReevAutoText(
    this.text, {
    super.key,
    this.style,
    this.maxLines,
    this.overflow,
  });
  final String text;
  final TextStyle? style;
  final int? maxLines;
  final TextOverflow? overflow;

  @override
  Widget build(BuildContext context) {
    final dir = firstStrongDirection(text) ?? Directionality.of(context);
    return Directionality(
      textDirection: dir,
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        widthFactor: 1,
        child: Text(
          text,
          style: style,
          maxLines: maxLines,
          overflow: overflow,
          textAlign: TextAlign.start,
        ),
      ),
    );
  }
}

/// Directional icon: mirrors in RTL (chevrons, back/forward arrows, send,
/// expand carets). Non-directional icons use a plain [Icon].
class ReevDirectionalIcon extends StatelessWidget {
  const ReevDirectionalIcon(this.icon, {super.key, this.size, this.color});
  final IconData icon;
  final double? size;
  final Color? color;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Icon(
      icon,
      size: size,
      color: color,
      textDirection: Directionality.of(context),
      applyTextScaling: false,
    ),
  );
}
