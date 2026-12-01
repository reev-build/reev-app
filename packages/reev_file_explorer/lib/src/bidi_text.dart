import 'package:material_ui/material_ui.dart';

/// Bidi helpers for names and paths. File names and paths are LTR data that
/// may contain Arabic runs; these keep the visual order readable in LTR and RTL.
final _rtlChars = RegExp(r'[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]');

bool hasRtlChars(String s) => _rtlChars.hasMatch(s);

const _fsi = '\u2068', _pdi = '\u2069';

/// "ملاحظات.md": isolates the extension as an LTR run so the dot stays on the
/// Latin side ("name.md", never "md.name").
String isolateFileName(String name) {
  final i = name.lastIndexOf('.');
  if (i <= 0 || !hasRtlChars(name)) return name;
  return '${name.substring(0, i)}\u200E${name.substring(i)}\u200E';
}

/// Isolates each Arabic segment of a path (FSI..PDI) so segments never
/// reorder across the "/" separators. The last segment's extension stays
/// outside its isolate, in the LTR run, so it reads "name.md" in an LTR path.
String isolatePathSegments(String path) {
  final segs = path.split('/');
  return [
    for (var i = 0; i < segs.length; i++)
      if (!hasRtlChars(segs[i]))
        segs[i]
      else if (i == segs.length - 1 && segs[i].lastIndexOf('.') > 0)
        '$_fsi${segs[i].substring(0, segs[i].lastIndexOf('.'))}$_pdi${segs[i].substring(segs[i].lastIndexOf('.'))}'
      else
        '$_fsi${segs[i]}$_pdi',
  ].join('/');
}

/// One-line name label. Latin names are laid out LTR (ellipsis after the
/// text) but stay on the start edge; Arabic names follow the ambient direction.
class BidiName extends StatelessWidget {
  const BidiName(this.text, {super.key, this.style, this.isPath = false, this.spans});
  final String text;
  final TextStyle? style;

  /// Paths are LTR data: LTR run, each Arabic segment isolated.
  final bool isPath;

  /// Optional prebuilt spans (already isolated) replacing [text].
  final List<InlineSpan>? spans;

  @override
  Widget build(BuildContext context) {
    final rtlName = !isPath && hasRtlChars(text);
    final dir = rtlName ? Directionality.of(context) : TextDirection.ltr;
    final shown = isPath ? isolatePathSegments(text) : isolateFileName(text);
    final label = Text.rich(
      spans != null ? TextSpan(children: spans) : TextSpan(text: shown),
      maxLines: 1,
      softWrap: false,
      overflow: TextOverflow.ellipsis,
      textDirection: dir,
      style: style,
    );
    return Align(alignment: AlignmentDirectional.centerStart, child: label);
  }
}
