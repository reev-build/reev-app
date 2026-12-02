/// Faithful port of lib/assistantDirectiveParser.ts (verbatim original,
/// assistant-directive-parser-original-67a169ef.tgz). Shared with the Rust
/// port in services; behaviors must stay identical.
library;

class ParsedAssistantDirective {
  const ParsedAssistantDirective({
    required this.start,
    required this.end,
    required this.name,
    required this.raw,
    required this.parameters,
  });
  final int start;
  final int end;
  final String name;
  final String raw;
  final Map<String, String>? parameters;
}

class AssistantDirectiveSyntaxOptions {
  const AssistantDirectiveSyntaxOptions({
    this.allowSmartQuotes = false,
    this.allowSingleColon = false,
    this.allowTripleColon = false,
  });
  final bool allowSmartQuotes;
  final bool allowSingleColon;
  final bool allowTripleColon;
}

class AssistantDirectivePrefixOptions {
  const AssistantDirectivePrefixOptions({
    this.minimumSingleColonPrefixLength = 2,
    this.singleColonDirectiveNames = const [],
    this.tripleColonDirectiveNames = const [],
  });
  final int minimumSingleColonPrefixLength;
  final List<String> singleColonDirectiveNames;
  final List<String> tripleColonDirectiveNames;
}

RegExp _createDirectiveStartPattern(
  String directiveName,
  AssistantDirectiveSyntaxOptions options,
) {
  final minimumColonCount = options.allowSingleColon ? 1 : 2;
  final maximumColonCount = options.allowTripleColon ? 3 : 2;
  return RegExp(
      '(?<!:):{$minimumColonCount,$maximumColonCount}${RegExp.escape(directiveName)}\\s*\\{');
}

class _QuoteState {
  const _QuoteState(this.open, this.close);
  final String open;
  final String close;
}

_QuoteState? _directiveQuoteState(
  String? character,
  AssistantDirectiveSyntaxOptions options,
) {
  if (character == '"' || character == "'") {
    return _QuoteState(character!, character);
  }
  if (!options.allowSmartQuotes) return null;
  if (character == '“') return const _QuoteState('“', '”');
  if (character == '‘') return const _QuoteState('‘', '’');
  return null;
}

int _findDirectiveClosingBrace(
  String content,
  int openBraceIndex,
  AssistantDirectiveSyntaxOptions options,
) {
  _QuoteState? quote;
  var escaped = false;
  for (var index = openBraceIndex + 1; index < content.length; index += 1) {
    final character = content[index];
    if (quote != null) {
      if (escaped) {
        escaped = false;
      } else if (character == '\\') {
        escaped = true;
      } else if (character == quote.close) {
        quote = null;
      }
      continue;
    }
    final quoteState = _directiveQuoteState(character, options);
    if (quoteState != null) {
      quote = quoteState;
    } else if (character == '}') {
      return index;
    }
  }
  return -1;
}

({int nextIndex, String value})? _parseQuotedValue(
  String source,
  int start,
  _QuoteState quote,
) {
  final value = StringBuffer();
  for (var index = start + 1; index < source.length; index += 1) {
    final character = source[index];
    if (character == quote.close) {
      return (nextIndex: index + 1, value: value.toString());
    }
    if (character != '\\' || index + 1 >= source.length) {
      value.write(character);
      continue;
    }
    final escapedCharacter = source[index + 1];
    if (escapedCharacter == quote.open ||
        escapedCharacter == quote.close ||
        escapedCharacter == '\\') {
      value.write(escapedCharacter);
    } else {
      // Directive 不是 JSON；未知转义必须保留反斜杠 (Windows paths).
      value.write('\\$escapedCharacter');
    }
    index += 1;
  }
  return null;
}

Map<String, String>? parseAssistantDirectiveParameters(
  String source, [
  AssistantDirectiveSyntaxOptions options =
      const AssistantDirectiveSyntaxOptions(),
]) {
  final parameters = <String, String>{};
  var index = 0;
  bool isSep(String ch) => ch.trim().isEmpty || ch == ',';
  bool isSpace(String ch) => ch.trim().isEmpty;

  while (index < source.length) {
    while (index < source.length && isSep(source[index])) {
      index += 1;
    }
    if (index >= source.length) return parameters;
    final nameMatch =
        RegExp(r'^[a-zA-Z_][a-zA-Z\d_-]*').firstMatch(source.substring(index));
    if (nameMatch == null) return null;
    final name = nameMatch.group(0)!;
    index += name.length;
    while (index < source.length && isSpace(source[index])) {
      index += 1;
    }
    if (index >= source.length || source[index] != '=') return null;
    index += 1;
    while (index < source.length && isSpace(source[index])) {
      index += 1;
    }
    if (index >= source.length) return null;

    String value;
    final quote = _directiveQuoteState(source[index], options);
    if (quote != null) {
      final parsedValue = _parseQuotedValue(source, index, quote);
      if (parsedValue == null) return null;
      value = parsedValue.value;
      index = parsedValue.nextIndex;
    } else {
      final valueStart = index;
      while (index < source.length && !isSep(source[index])) {
        index += 1;
      }
      value = source.substring(valueStart, index);
      if (value.isEmpty) return null;
    }

    if (index < source.length && !isSep(source[index])) return null;
    parameters[name] = value;
  }
  return parameters;
}

List<ParsedAssistantDirective> extractAssistantDirectives(
  String content,
  String directiveName, [
  AssistantDirectiveSyntaxOptions options =
      const AssistantDirectiveSyntaxOptions(),
]) {
  if (content.trim().isEmpty || directiveName.trim().isEmpty) return const [];
  final startPattern = _createDirectiveStartPattern(directiveName, options);
  final directives = <ParsedAssistantDirective>[];
  var consumedUntil = 0;
  for (final match in startPattern.allMatches(content)) {
    final start = match.start;
    if (start < consumedUntil) continue;
    final openBraceIndex = start + match.group(0)!.lastIndexOf('{');
    if (openBraceIndex < start) continue;
    final closingBraceIndex =
        _findDirectiveClosingBrace(content, openBraceIndex, options);
    if (closingBraceIndex < 0) continue;
    final end = closingBraceIndex + 1;
    consumedUntil = end;
    directives.add(ParsedAssistantDirective(
      start: start,
      end: end,
      name: directiveName,
      raw: content.substring(start, end),
      parameters: parseAssistantDirectiveParameters(
        content.substring(openBraceIndex + 1, closingBraceIndex),
        options,
      ),
    ));
  }
  return directives;
}

List<(int, int)> _mergeRanges(List<(int, int)> ranges) {
  final sorted = [...ranges]..sort((a, b) => a.$1.compareTo(b.$1));
  final merged = <(int, int)>[];
  for (final range in sorted) {
    if (merged.isNotEmpty && range.$1 <= merged.last.$2) {
      final last = merged.last;
      merged[merged.length - 1] =
          (last.$1, range.$2 > last.$2 ? range.$2 : last.$2);
    } else {
      merged.add(range);
    }
  }
  return merged;
}

List<(int, int)> findMarkdownCodeRanges(String content) {
  final ranges = <(int, int)>[];
  final fencedRanges = <(int, int)>[];
  ({String character, int length, int start})? fence;
  var lineStart = 0;
  while (lineStart < content.length) {
    final newlineIndex = content.indexOf('\n', lineStart);
    final lineEnd = newlineIndex < 0 ? content.length : newlineIndex + 1;
    final line = content.substring(
        lineStart, newlineIndex < 0 ? content.length : newlineIndex);
    final marker = RegExp(r'^ {0,3}(`{3,}|~{3,})').firstMatch(line)?.group(1);
    if (marker != null) {
      if (fence == null) {
        fence = (character: marker[0], length: marker.length, start: lineStart);
      } else if (marker[0] == fence.character && marker.length >= fence.length) {
        fencedRanges.add((fence.start, lineEnd));
        fence = null;
      }
    }
    lineStart = lineEnd;
  }
  if (fence != null) fencedRanges.add((fence.start, content.length));
  ranges.addAll(fencedRanges);

  for (final match in RegExp(r'<(code|pre)(?:\s[^>]*)?>[\s\S]*?</\1\s*>', caseSensitive: false)
      .allMatches(content)) {
    ranges.add((match.start, match.start + match.group(0)!.length));
  }

  bool isFenced(int index) =>
      fencedRanges.any((r) => index >= r.$1 && index < r.$2);
  var index = 0;
  while (index < content.length) {
    if (content[index] != '`' || isFenced(index)) {
      index += 1;
      continue;
    }
    var markerLength = 1;
    while (index + markerLength < content.length &&
        content[index + markerLength] == '`') {
      markerLength += 1;
    }
    final marker = '`' * markerLength;
    final closingIndex = content.indexOf(marker, index + markerLength);
    if (closingIndex < 0 || isFenced(closingIndex)) {
      index += markerLength;
      continue;
    }
    ranges.add((index, closingIndex + markerLength));
    index = closingIndex + markerLength;
  }
  return _mergeRanges(ranges);
}

bool overlapsAssistantTextRanges(
        int start, int end, List<(int, int)> ranges) =>
    ranges.any((r) => start < r.$2 && end > r.$1);

int? findUnclosedAssistantDirectiveStart(
  String content,
  String directiveName, [
  List<(int, int)> protectedRanges = const [],
  AssistantDirectiveSyntaxOptions options =
      const AssistantDirectiveSyntaxOptions(),
  bool Function(String source)? isParameterPrefix,
]) {
  final startPattern = _createDirectiveStartPattern(directiveName, options);
  int? unclosedStart;
  for (final match in startPattern.allMatches(content)) {
    final start = match.start;
    final openBraceIndex = start + match.group(0)!.lastIndexOf('{');
    if (openBraceIndex < start ||
        overlapsAssistantTextRanges(
            start, openBraceIndex + 1, protectedRanges)) {
      continue;
    }
    if (_findDirectiveClosingBrace(content, openBraceIndex, options) < 0) {
      final parameterPrefix = content.substring(openBraceIndex + 1);
      _QuoteState? quote;
      var escaped = false;
      for (var ci = 0; ci < parameterPrefix.length; ci++) {
        final character = parameterPrefix[ci];
        if (quote != null) {
          if (escaped) {
            escaped = false;
          } else if (character == '\\') {
            escaped = true;
          } else if (character == quote.close) {
            quote = null;
          }
        } else {
          quote = _directiveQuoteState(character, options);
        }
      }
      final isPrefix = isParameterPrefix?.call(parameterPrefix) == true ||
          parseAssistantDirectiveParameters(parameterPrefix, options) != null ||
          quote != null ||
          RegExp(r'(?:^|[\s,])[a-zA-Z_][a-zA-Z\d_-]*\s*(?:=\s*)?$')
              .hasMatch(parameterPrefix);
      if (isPrefix) unclosedStart = start;
    }
  }
  return unclosedStart;
}

int? findAssistantDirectivePrefixStart(
  String content,
  List<String> directiveNames, [
  List<(int, int)> protectedRanges = const [],
  AssistantDirectivePrefixOptions options =
      const AssistantDirectivePrefixOptions(),
]) {
  final singleColonNames = options.singleColonDirectiveNames.toSet();
  final tripleColonNames = options.tripleColonDirectiveNames.toSet();
  final minimumSingleColonPrefixLength =
      options.minimumSingleColonPrefixLength;

  for (var index = content.length - 1; index >= 0; index -= 1) {
    if (content[index] != ':') continue;
    if (index > 0 && content[index - 1] == ':') continue;
    if (overlapsAssistantTextRanges(index, index + 1, protectedRanges)) {
      continue;
    }
    final suffix = content.substring(index);
    final isPrefix = directiveNames.any((directiveName) {
      final canonicalName = '::$directiveName';
      final tripleColonName = ':::$directiveName';
      if (tripleColonNames.contains(directiveName) &&
          suffix.startsWith(':::') &&
          (tripleColonName.startsWith(suffix) ||
              (suffix.startsWith(tripleColonName) &&
                  RegExp(r'^\s*$')
                      .hasMatch(suffix.substring(tripleColonName.length))))) {
        return true;
      }
      if (suffix.startsWith('::') &&
          (canonicalName.startsWith(suffix) ||
              (suffix.startsWith(canonicalName) &&
                  RegExp(r'^\s*$')
                      .hasMatch(suffix.substring(canonicalName.length))))) {
        return true;
      }
      if (!singleColonNames.contains(directiveName) ||
          suffix.length < minimumSingleColonPrefixLength) {
        return false;
      }
      final compatibilityName = ':$directiveName';
      if (compatibilityName.startsWith(suffix)) return true;
      return suffix.startsWith(compatibilityName) &&
          RegExp(r'^\s*$')
              .hasMatch(suffix.substring(compatibilityName.length));
    });
    if (isPrefix) return index;
  }
  return null;
}
