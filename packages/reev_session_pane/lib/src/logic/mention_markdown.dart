/// Port of source/ui/src/mentions/mentionMarkdown.ts: canonical markdown
/// carriers for picked mentions, and the parser that rebuilds typed parts
/// for message bubbles.
library;

import 'mention_types.dart';

final _linkMentionMarkdownPattern =
    RegExp(r'\[((?:\\.|[^\\\]])*)\]\((?:<((?:\\.|[^>])*?)>|((?:\\.|[^)])*))\)');
final _inlineMentionTokenPattern = RegExp(
    r'(^|\s)(\$[a-zA-Z0-9._-]+|/[a-zA-Z0-9._-]+|@[a-zA-Z0-9._-]+|#sess_[a-zA-Z0-9._-]+)(?=$|\s)');

String escapeMarkdownLabel(String label) =>
    label.replaceAll(r'\', r'\\').replaceAll('[', r'\[').replaceAll(']', r'\]');

String escapeMarkdownDestination(String destination) =>
    destination.replaceAll(r'\', r'\\').replaceAll('>', r'\>');

String unescapeMarkdownText(String text) {
  final out = StringBuffer();
  for (var i = 0; i < text.length; i++) {
    if (text[i] == r'\' && i + 1 < text.length) {
      out.write(text[i + 1]);
      i++;
      continue;
    }
    out.write(text[i]);
  }
  return out.toString();
}

String normalizeMarkdownDestination(String destination) {
  if (destination.startsWith('/') ||
      destination.startsWith('./') ||
      destination.startsWith('../') ||
      destination.startsWith('#') ||
      RegExp(r'^[a-zA-Z][a-zA-Z\d+.-]*:').hasMatch(destination)) {
    return destination;
  }
  // A bare `foo/bar.ts` would harden into a custom `foo:` protocol and render
  // as [blocked]; prefix ./ so it is a plain relative-path link.
  return './$destination';
}

String _normalizeFileMentionRelativePath(String relativePath, String kind) {
  final trimmed = relativePath.trim();
  if (kind == 'directory') {
    return '${trimmed.replaceAll(RegExp(r'[\\/]+$'), '')}/';
  }
  return trimmed;
}

String buildFileMentionMarkdown(String relativePath, String label,
    [String kind = 'file']) {
  final normalized = _normalizeFileMentionRelativePath(relativePath, kind);
  return '[${escapeMarkdownLabel(label)}]'
      '(${escapeMarkdownDestination(normalizeMarkdownDestination(normalized))})';
}

String buildSkillMentionMarkdown(String label, [String? skillPath]) {
  if (skillPath == null) return '\$$label';
  return '[${escapeMarkdownLabel('\$$label')}]'
      '(${escapeMarkdownDestination(normalizeMarkdownDestination(skillPath))})';
}

String buildSubagentMentionMarkdown(String label) => '@$label';

String buildSessionMentionMarkdown(String sessionId, [String? label]) {
  final trimmed = label?.trim() ?? '';
  if (trimmed.isEmpty || trimmed == sessionId) return '#$sessionId';
  return '[${escapeMarkdownLabel('#$trimmed')}]'
      '(#${escapeMarkdownDestination(sessionId)})';
}

/// Canonical persistence carrier for plugin references:
/// `[@Label](plugin://stable-id)`. Identity lives in the destination only.
String buildPluginMentionMarkdown(String label, String pluginId) =>
    '[${escapeMarkdownLabel('@$label')}](plugin://${escapeMarkdownDestination(pluginId)})';

String buildMentionMarkdown(MentionItem item) {
  switch (item.category) {
    case MentionCategory.files:
      return buildFileMentionMarkdown(
        item.data?.relativePath ?? item.value,
        item.label,
        item.data?.kind == 'directory' ? 'directory' : 'file',
      );
    case MentionCategory.skills:
      // Skills serialize as [$Label](path) so the message keeps a stable
      // link carrier; legacy data without a path falls back to `$slug`.
      return buildSkillMentionMarkdown(item.value, item.data?.path);
    case MentionCategory.subagents:
      return buildSubagentMentionMarkdown(item.value);
    case MentionCategory.sessions:
      return buildSessionMentionMarkdown(item.value, item.label);
    case MentionCategory.plugins:
      return buildPluginMentionMarkdown(
          item.label, item.data?.pluginId ?? item.value);
    case MentionCategory.commands:
    case MentionCategory.whiteboards:
      return '@${item.value}';
  }
}

/// Bubble plain-text view: link labels survive, `@` prefix is stripped.
String renderMentionMarkdownAsPlainText(String content) =>
    content.replaceAllMapped(_linkMentionMarkdownPattern, (m) {
      final label = unescapeMarkdownText(m.group(1) ?? '');
      return label.startsWith('@') ? label.substring(1) : label;
    });

enum MentionTextPartType {
  text,
  file,
  directory,
  skill,
  command,
  subagent,
  session,
  plugin
}

class MentionTextPart {
  const MentionTextPart(this.type,
      {this.text = '', this.label = '', this.pluginId});
  final MentionTextPartType type;
  final String text;
  final String label;
  final String? pluginId;
}

final _pluginStableIdPattern =
    RegExp(r'^[A-Za-z0-9][A-Za-z0-9._-]*@[A-Za-z0-9][A-Za-z0-9._-]*$');

String? parsePluginStableId(String destination) {
  if (!destination.startsWith('plugin://')) return null;
  final candidate = destination.substring('plugin://'.length);
  return candidate.length <= 256 && _pluginStableIdPattern.hasMatch(candidate)
      ? candidate
      : null;
}

/// Human-readable skill title for bubbles: `code-review` -> `Code Review`.
/// Phrases with spaces (and no - or _) pass through untouched.
String formatSkillMentionDisplayLabel(String label) {
  final t = label.trim();
  if (t.isEmpty) return label;
  if (t.contains(' ') && !t.contains('-') && !t.contains('_')) return t;
  final words = t.split(RegExp(r'[-_]')).where((w) => w.isNotEmpty).toList();
  if (words.isEmpty) return label;
  return words
      .map((w) => w[0].toUpperCase() + w.substring(1).toLowerCase())
      .join(' ');
}

bool isDirectoryMentionDestination(String destination) =>
    RegExp(r'[\\/]$').hasMatch(destination);

List<MentionTextPart> _parseInlineMentionTokens(String segment) {
  final parts = <MentionTextPart>[];
  var cursor = 0;
  for (final match in _inlineMentionTokenPattern.allMatches(segment)) {
    final prefix = match.group(1) ?? '';
    final token = match.group(2) ?? '';
    if (token.isEmpty) continue;
    final tokenStart = match.start + prefix.length;
    if (tokenStart > cursor) {
      parts.add(MentionTextPart(MentionTextPartType.text,
          text: segment.substring(cursor, tokenStart)));
    }
    if (token.startsWith(r'$')) {
      parts.add(MentionTextPart(MentionTextPartType.skill,
          label: token.substring(1)));
    } else if (token.startsWith('/')) {
      parts.add(MentionTextPart(MentionTextPartType.command,
          label: token.substring(1)));
    } else if (token.startsWith('@')) {
      parts.add(MentionTextPart(MentionTextPartType.subagent,
          label: token.substring(1)));
    } else if (token.startsWith('#')) {
      parts.add(MentionTextPart(MentionTextPartType.session,
          label: token.substring(1)));
    } else {
      parts.add(MentionTextPart(MentionTextPartType.text, text: token));
    }
    cursor = tokenStart + token.length;
  }
  if (cursor < segment.length) {
    parts.add(MentionTextPart(MentionTextPartType.text,
        text: segment.substring(cursor)));
  }
  return parts;
}

/// Rebuild typed parts from a message body: markdown links become
/// file/directory/skill/session/plugin parts, bare inline tokens become
/// skill/command/subagent/session parts, the rest is text.
List<MentionTextPart> parseMentionMarkdown(String content) {
  final parts = <MentionTextPart>[];
  var cursor = 0;
  for (final match in _linkMentionMarkdownPattern.allMatches(content)) {
    final label = unescapeMarkdownText(match.group(1) ?? '');
    final destination = match.group(2) ?? match.group(3) ?? '';
    if (match.start > cursor) {
      parts.addAll(
          _parseInlineMentionTokens(content.substring(cursor, match.start)));
    }
    if (RegExp(r'^#sess_[a-zA-Z0-9._-]+$').hasMatch(destination)) {
      parts.add(MentionTextPart(MentionTextPartType.session,
          label: label.startsWith('#') ? label.substring(1) : label));
    } else if (destination.startsWith('plugin://')) {
      // Plugin references never fall into the file branch; a valid stable
      // id is kept, an invalid destination stays display-only.
      final pluginId = parsePluginStableId(destination);
      parts.add(MentionTextPart(MentionTextPartType.plugin,
          label: label.startsWith('@') ? label.substring(1) : label,
          pluginId: pluginId));
    } else if (label.startsWith(r'$')) {
      parts.add(MentionTextPart(MentionTextPartType.skill,
          label: label.substring(1)));
    } else if (isDirectoryMentionDestination(destination)) {
      parts.add(MentionTextPart(MentionTextPartType.directory,
          label: label.startsWith('@') ? label.substring(1) : label));
    } else {
      parts.add(MentionTextPart(MentionTextPartType.file,
          label: label.startsWith('@') ? label.substring(1) : label));
    }
    cursor = match.end;
  }
  if (cursor < content.length) {
    parts.addAll(_parseInlineMentionTokens(content.substring(cursor)));
  }
  return parts;
}
