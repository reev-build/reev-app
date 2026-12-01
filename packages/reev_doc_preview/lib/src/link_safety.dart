/// Port of officeFilePreview.ts sanitizeDocumentHref. Document content is
/// untrusted: only http(s) and in-document anchors survive.
String? sanitizeDocumentHref(Object? value) {
  if (value is! String) return null;
  final href = value.trim();
  if (href.isEmpty) return null;
  for (final r in href.runes) {
    if (r <= 0x1f || (r >= 0x7f && r <= 0x9f)) return null;
  }
  if (href.startsWith('#')) {
    return href.length > 1 && !RegExp('[\\s<>"\']').hasMatch(href) ? href : null;
  }
  final scheme = RegExp(r'^([a-z][a-z0-9+.-]*):', caseSensitive: false).firstMatch(href)?.group(1)?.toLowerCase();
  if (scheme != 'http' && scheme != 'https') return null;
  final u = Uri.tryParse(href);
  return u != null && (u.scheme == 'http' || u.scheme == 'https') ? href : null;
}
