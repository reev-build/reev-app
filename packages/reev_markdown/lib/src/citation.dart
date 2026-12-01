import 'directive_parser.dart';
import 'file_link.dart';

/// Port of zcodeFileCitation.ts / zcodeFileCitationRemarkPlugin.ts.
const citationDirectiveName = 'zcode-file-citation';

/// Marker in the link title that lets the view upgrade the chip to a card.
const citationLinkTitle = 'zcode-citation';
const _syntax = DirectiveSyntax(
  allowSingleColon: true,
  allowSmartQuotes: true,
  allowTripleColon: true,
);

enum CitationPreviewKind { docx, xlsx, pptx, pdf, video, audio }

class FileCitation {
  const FileCitation({
    required this.start,
    required this.end,
    required this.raw,
    this.path,
    this.purpose,
    this.artifactKind,
  });
  final int start, end;
  final String raw;
  final String? path, purpose, artifactKind;
  @override
  bool operator ==(Object other) =>
      other is FileCitation &&
      other.start == start &&
      other.end == end &&
      other.raw == raw &&
      other.path == path &&
      other.purpose == purpose &&
      other.artifactKind == artifactKind;
  @override
  int get hashCode => Object.hash(start, end, raw, path, purpose, artifactKind);
}

List<FileCitation> extractCitationDirectives(String content) =>
    extractDirectives(content, citationDirectiveName, _syntax).map((d) {
      final p = d.parameters;
      final path = p?['path']?.trim();
      return FileCitation(
        start: d.start,
        end: d.end,
        raw: d.raw,
        path: (path != null && path.isNotEmpty) ? path : null,
        purpose: p?['purpose'],
        artifactKind: p?['artifact_kind'],
      );
    }).toList();

List<FileCitation> extractCitations(String content) =>
    extractCitationDirectives(content).where((c) => c.path != null).toList();

/// Streaming only: hide an unclosed citation tail (and a partial directive
/// prefix). A malformed directive followed by normal text stays visible so a
/// missing `}` cannot swallow the rest of the answer. Code is protected.
String projectCitationsForStreaming(String content, {required bool streaming}) {
  if (!streaming || content.isEmpty) return content;
  final protectedRanges = findMarkdownCodeRanges(content);
  final unclosed = findUnclosedDirectiveStart(
    content,
    citationDirectiveName,
    protectedRanges,
    _syntax,
  );
  if (unclosed == null) {
    final prefix = findDirectivePrefixStart(
      content,
      ['code-comment', citationDirectiveName],
      protectedRanges,
      minSingleColonPrefixLength: ':zcode'.length,
      singleColonNames: {citationDirectiveName},
      tripleColonNames: {citationDirectiveName},
    );
    return prefix == null ? content : content.substring(0, prefix);
  }
  return content.substring(0, unclosed);
}

const _artifactToKind = {
  'audio': CitationPreviewKind.audio,
  'document': CitationPreviewKind.docx,
  'presentation': CitationPreviewKind.pptx,
  'video': CitationPreviewKind.video,
  'workbook': CitationPreviewKind.xlsx,
};
const _extToKind = {
  '.docx': CitationPreviewKind.docx,
  '.flac': CitationPreviewKind.audio,
  '.m4a': CitationPreviewKind.audio,
  '.m4v': CitationPreviewKind.video,
  '.mov': CitationPreviewKind.video,
  '.mp3': CitationPreviewKind.audio,
  '.mp4': CitationPreviewKind.video,
  '.ogg': CitationPreviewKind.audio,
  '.opus': CitationPreviewKind.audio,
  '.pdf': CitationPreviewKind.pdf,
  '.pptx': CitationPreviewKind.pptx,
  '.xlsx': CitationPreviewKind.xlsx,
  '.wav': CitationPreviewKind.audio,
  '.webm': CitationPreviewKind.video,
  '.weba': CitationPreviewKind.audio,
};

CitationPreviewKind? resolveCitationPreviewKind({
  String? artifactKind,
  required String path,
}) {
  final p = path.trim().toLowerCase();
  CitationPreviewKind? inferred;
  for (final e in _extToKind.entries) {
    if (p.endsWith(e.key)) {
      inferred = e.value;
      break;
    }
  }
  if (artifactKind == null) return inferred;
  final k = _artifactToKind[artifactKind.trim().toLowerCase()];
  return k != null && k == inferred ? k : null;
}

/// Replace inline citation directives in prose with `[leaf](path)` markdown
/// links (code ranges protected), exactly as the remark plugin does for text
/// nodes. Unresolvable ones (out of workspace) are left as text.
String citationsToLinks(
  String content, {
  String? workspacePath,
  String? homePath,
}) {
  if (!content.contains(citationDirectiveName)) return content;
  final code = findMarkdownCodeRanges(content);
  final out = StringBuffer();
  var cursor = 0;
  for (final c in extractCitations(content)) {
    if (overlapsRanges(c.start, c.end, code)) continue;
    final resolved = resolveFileLink(
      workspacePath,
      c.path!,
      homePath: homePath,
    );
    if (resolved == null) continue;
    out.write(content.substring(cursor, c.start));
    final leaf =
        resolved.path
            .replaceAll(r'\', '/')
            .split('/')
            .where((s) => s.isNotEmpty)
            .lastOrNull ??
        c.path!;
    final label = leaf.replaceAllMapped(
      RegExp(r'[\[\]\\]'),
      (m) => '\\${m[0]}',
    );
    final dest = '<${resolved.path.replaceAll('>', '%3E')}>';
    String clean(String? v) => (v ?? '').replaceAll(RegExp(r'[|"\s]'), '');
    out.write(
      '[$label]($dest "$citationLinkTitle|${clean(c.artifactKind)}|${clean(c.purpose)}")',
    );
    cursor = c.end;
  }
  out.write(content.substring(cursor));
  return out.toString();
}
