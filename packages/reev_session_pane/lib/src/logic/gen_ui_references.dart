/// Port of ui/src/gen-ui/domain/references.ts + sourceFiles.ts, on the
/// faithful port of lib/assistantDirectiveParser.ts
/// (assistant_directive_parser.dart). Keep behaviors identical to the Rust
/// parser (engine overlay46 / services, tests/gen_ui_references.rs).
library;

import 'assistant_directive_parser.dart';
import 'gen_ui_contract.dart';

/// PUA JSON marker: E200 'visualize' E202 {json} E201.
const genUiMarkerOpen = 'visualize';
const genUiMarkerClose = '';

sealed class GenUiPart {
  const GenUiPart();
}

class GenUiTextPart extends GenUiPart {
  const GenUiTextPart(this.text);
  final String text;

  @override
  bool operator ==(Object other) =>
      other is GenUiTextPart && other.text == text;
  @override
  int get hashCode => text.hashCode;
}

class GenUiReferencePart extends GenUiPart {
  const GenUiReferencePart(this.reference, this.offset);
  final GenUiReference reference;
  final int offset;

  @override
  bool operator ==(Object other) =>
      other is GenUiReferencePart &&
      other.reference == reference &&
      other.offset == offset;
  @override
  int get hashCode => Object.hash(reference, offset);
}

class GenUiPendingPart extends GenUiPart {
  const GenUiPendingPart();

  @override
  bool operator ==(Object other) => other is GenUiPendingPart;
  @override
  int get hashCode => 0;
}

class GenUiInvalidPart extends GenUiPart {
  const GenUiInvalidPart();

  @override
  bool operator ==(Object other) => other is GenUiInvalidPart;
  @override
  int get hashCode => 1;
}

class GenUiReferenceResolutionContext {
  const GenUiReferenceResolutionContext({
    this.workspacePath,
    this.workspaceIdentity,
    this.remoteSessionId,
  });
  final String? workspacePath;
  final String? workspaceIdentity;
  final String? remoteSessionId;
}

final _kebabHtml = RegExp(r'^[a-z0-9]+(?:-[a-z0-9]+)*\.html$');

String _normalizeBasename(String name) {
  var out = name.toLowerCase().replaceAll('_', '-');
  out = out.replaceAll(RegExp(r'\s+'), '-');
  if (!out.endsWith('.html')) out = '$out.html';
  return out;
}

/// §33.7/§33.8: relative paths join the workspace root; every basename is
/// normalized (lowercase, underscores/whitespace to dashes, .html appended).
Object? resolveGenUiCandidatePath(
  Object? raw,
  GenUiReferenceResolutionContext context,
) {
  if (raw is! Map) return raw;
  final input = Map<Object?, Object?>.from(raw);
  final path = input['path'];
  if (path is! String) return raw;
  if (path.startsWith('/')) {
    final segments = path.split('/');
    final name = _normalizeBasename(segments.last);
    if (_kebabHtml.hasMatch(name)) {
      segments[segments.length - 1] = name;
      return {...input, 'path': segments.join('/')};
    }
    return raw;
  }
  final base = context.workspacePath?.trim();
  if (base == null || base.isEmpty) return raw;
  final joined =
      '${base.replaceAll(RegExp(r'/+$'), '')}/${path.replaceAll(RegExp(r'^/+'), '')}';
  final segments = joined.split('/');
  final name = _normalizeBasename(segments.last);
  if (!_kebabHtml.hasMatch(name)) return {...input, 'path': joined};
  segments[segments.length - 1] = name;
  return {...input, 'path': segments.join('/')};
}

const _jsonString = r'"(?:[^"\\\r\n]|\\.)*"';
final RegExp _jsonParameterPrefix = RegExp(
  '^\\s*(?:$_jsonString\\s*:\\s*$_jsonString\\s*,\\s*)*'
  '(?:$_jsonString(?:\\s*:\\s*(?:$_jsonString)?)?)?\\s*\$',
);

class _Candidate {
  _Candidate(this.start, this.end, this.decode);
  final int start;
  final int end;
  final Object? Function() decode;
}

/// projectGenUiReferences: split assistant text into text / ui / pending /
/// invalid parts. Code ranges are excluded, only complete references render,
/// and only after message completion.
List<GenUiPart> projectGenUiReferences(
  String text,
  bool completed, [
  GenUiReferenceResolutionContext? resolution,
]) {
  final ranges = findMarkdownCodeRanges(text);
  final parts = <GenUiPart>[];
  final candidates = <_Candidate>[];

  for (final directive in extractAssistantDirectives(text, 'visualize')) {
    candidates.add(_Candidate(directive.start, directive.end, () {
      final parameters = directive.parameters;
      if (parameters != null) return parameters;
      return parseJsonLiteral(
          directive.raw.substring(directive.raw.indexOf('{')));
    }));
  }
  final unclosed = findUnclosedAssistantDirectiveStart(
    text,
    'visualize',
    ranges,
    const AssistantDirectiveSyntaxOptions(),
    (source) => _jsonParameterPrefix.hasMatch(source),
  );
  if (unclosed != null) {
    candidates.add(_Candidate(unclosed, text.length, () => null));
  }
  // §33.8: bare `::visualize <path>` form.
  for (final match
      in RegExp(r'(?<!:)::visualize\s+([^\n\r]+?)(?:\n|$)').allMatches(text)) {
    final rawPath = (match.group(1) ?? '').trim();
    if (rawPath.isEmpty) continue;
    candidates.add(_Candidate(match.start, match.start + match.group(0)!.length,
        () => {'path': rawPath}));
  }
  // Unicode JSON marker form.
  var searchFrom = 0;
  while (true) {
    final start = text.indexOf(genUiMarkerOpen, searchFrom);
    if (start < 0) break;
    searchFrom = start + genUiMarkerOpen.length;
    final end = text.indexOf(genUiMarkerClose, start + genUiMarkerOpen.length);
    candidates.add(_Candidate(
      start,
      end < 0 ? text.length : end + 1,
      () => end < 0
          ? null
          : parseJsonLiteral(
              text.substring(start + genUiMarkerOpen.length, end)),
    ));
  }

  candidates.sort((a, b) => a.start.compareTo(b.start));
  var cursor = 0;
  for (final candidate in candidates) {
    final start = candidate.start;
    final end = candidate.end;
    if (_inRanges(ranges, start) || start < cursor) continue;
    if (start > cursor) {
      parts.add(GenUiTextPart(text.substring(cursor, start)));
    }
    cursor = end;
    if (!completed) {
      parts.add(const GenUiPendingPart());
      continue;
    }
    try {
      final decoded = candidate.decode();
      final resolved = resolveGenUiCandidatePath(
          decoded, resolution ?? const GenUiReferenceResolutionContext());
      parts.add(GenUiReferencePart(GenUiReference.parse(resolved), start));
    } catch (_) {
      parts.add(const GenUiInvalidPart());
    }
  }

  var tailEnd = text.length;
  if (!completed) {
    final prefix =
        findAssistantDirectivePrefixStart(text, ['visualize'], ranges);
    if (prefix != null && prefix >= cursor) tailEnd = prefix;
    final index = text.lastIndexOf(genUiMarkerOpen.substring(0, 1));
    if (index >= cursor &&
        !_inRanges(ranges, index) &&
        genUiMarkerOpen.startsWith(text.substring(index))) {
      tailEnd = tailEnd < index ? tailEnd : index;
    }
  }
  final tail = text.substring(cursor, tailEnd);
  if (tail.isNotEmpty) parts.add(GenUiTextPart(tail));
  return parts;
}

bool _inRanges(List<(int, int)> ranges, int index) =>
    ranges.any((r) => index >= r.$1 && index < r.$2);

/// collectGenUiSourcePaths: validated paths of complete references, for
/// hiding widget sources from the file-change summary and duplicate HTML
/// preview cards.
List<String> collectGenUiSourcePaths(String text) => [
      ...{
        for (final part in projectGenUiReferences(text, true))
          if (part is GenUiReferencePart) part.reference.path,
      }
    ];

bool matchesGenUiSourcePath(String path, List<String> sources) {
  String normalize(String value) =>
      value.replaceAll(r'\', '/').replaceAll(RegExp(r'/+'), '/');
  final candidate = normalize(path);
  return sources.any((source) => normalize(source) == candidate);
}
