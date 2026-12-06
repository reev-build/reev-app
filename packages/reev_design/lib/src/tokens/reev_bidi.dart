import 'package:material_ui/material_ui.dart';

import 'reev_legible.dart';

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

/// Characters in the Arabic blocks that UAX#9 classes as weak or neutral
/// (AN, EN, CS, ET, NSM, ON), so they never decide a paragraph direction.
bool _isWeakArabicBlock(int r) =>
    (r >= 0x0600 && r <= 0x0605) || // number signs (AN)
    r == 0x060C || // Arabic comma (CS)
    r == 0x061B || // Arabic semicolon (ON)
    r == 0x061F || // Arabic question mark (ON)
    (r >= 0x064B && r <= 0x065F) || // harakat (NSM)
    (r >= 0x0660 && r <= 0x066C) || // Arabic-Indic digits, % and separators
    r == 0x0670 ||
    r == 0x06DD ||
    (r >= 0x06F0 && r <= 0x06F9); // extended Arabic-Indic digits (EN)

/// Direction of the first strong character (per-paragraph "plaintext"
/// direction), or null when the text has no strong character.
TextDirection? firstStrongDirection(String text) {
  for (final r in text.runes) {
    if ((r >= 0x41 && r <= 0x5A) ||
        (r >= 0x61 && r <= 0x7A) ||
        (r >= 0xC0 && r <= 0x24F)) {
      return TextDirection.ltr;
    }
    if (_isWeakArabicBlock(r)) continue;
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
          style: reevSafeStyle(context, style),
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

/// Glyphs whose meaning is a real-world reference rather than a direction in
/// the sentence: a clock hand, a refresh arc, a question mark. Material marks
/// two of the ones we use as matchTextDirection, so they mirror in RTL on their
/// own - a mirrored question mark reads as a broken glyph and a flipped
/// clipboard is quietly wrong. These are pinned to LTR wherever they render.
final kReferenceGlyphs = <IconData>{
  Icons.help_outline,
  Icons.assignment_outlined,
};

/// [Icon] that applies the reference-glyph rule: a glyph in [kReferenceGlyphs]
/// never mirrors, every other glyph follows the ambient direction exactly as
/// Material intends. Use this in place of a bare [Icon] for any glyph that can
/// appear in both directions, and never wrap one in a Transform.flip - the
/// glyphs that mirror already do it themselves.
class ReevIcon extends StatelessWidget {
  const ReevIcon(this.icon, {super.key, this.size, this.color});

  final IconData? icon;
  final double? size;
  final Color? color;

  @override
  Widget build(BuildContext context) => Icon(
        icon,
        size: size,
        color: color,
        textDirection:
            kReferenceGlyphs.contains(icon) ? TextDirection.ltr : null,
      );
}

/// True when [text] contains Arabic-script letters. Arabic is a cursive
/// script: any nonzero letterSpacing disables letter joining and renders
/// isolated forms, so tracking must never reach Arabic text.
bool hasCursiveLetters(String text) {
  for (final r in text.runes) {
    if ((r >= 0x0620 && r <= 0x063F) || // Arabic letters
        (r >= 0x0641 && r <= 0x064A) ||
        (r >= 0x066E && r <= 0x066F) ||
        (r >= 0x0671 && r <= 0x06D3) ||
        r == 0x06D5 ||
        (r >= 0x06EE && r <= 0x06EF) ||
        (r >= 0x06FA && r <= 0x06FC) ||
        (r >= 0x0750 && r <= 0x077F) || // Arabic Supplement
        (r >= 0x08A0 && r <= 0x08FF) || // Arabic Extended-A
        (r >= 0xFB50 && r <= 0xFDCF) || // Presentation Forms A (letters)
        (r >= 0xFE70 && r <= 0xFE74) ||
        (r >= 0xFE76 && r <= 0xFEFC)) {
      // Presentation Forms B (letters)
      return true;
    }
  }
  return false;
}
