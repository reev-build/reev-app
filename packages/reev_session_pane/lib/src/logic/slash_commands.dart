/// Port of source/ui/src/v4/slashCommands.ts: the App-layer consumption
/// gate for visible slash commands (/compact, /goal, /side, /btw).
library;

sealed class V4VisibleSlashCommand {
  const V4VisibleSlashCommand(this.displayText);
  final String displayText;
}

class V4CompactCommand extends V4VisibleSlashCommand {
  const V4CompactCommand(super.displayText);
}

class V4SendGoalCommand extends V4VisibleSlashCommand {
  const V4SendGoalCommand(this.objective, super.displayText);
  final String objective;
}

class V4ResumeGoalCommand extends V4VisibleSlashCommand {
  const V4ResumeGoalCommand(super.displayText);
}

class V4EmptyGoalCommand extends V4VisibleSlashCommand {
  const V4EmptyGoalCommand(super.displayText);
}

class V4UnsupportedGoalCommand extends V4VisibleSlashCommand {
  const V4UnsupportedGoalCommand(this.action, super.displayText);
  final String action;
}

class SelectionSideSlashCommand {
  const SelectionSideSlashCommand(this.command, this.text, this.displayText);

  /// 'side' | 'btw'.
  final String command;
  final String text;
  final String displayText;
}

final _goalCommandRe =
    RegExp(r'^\/(?:goal|target)(?:\s|$)', caseSensitive: false);

/// Parses the whole composer content as a visible slash command. Any
/// attachment (picked files or structured context) disables slash commands
/// entirely.
V4VisibleSlashCommand? parseV4VisibleSlashCommand(
  String content, {
  int attachmentCount = 0,
  int contextAttachmentCount = 0,
}) {
  final displayText = content.trim();
  if (!displayText.startsWith('/')) return null;
  final match =
      RegExp(r'^\/([^\s]+)(?:\s+([\s\S]*))?$').firstMatch(displayText);
  if (match == null) return null;
  final commandName = (match.group(1) ?? '').toLowerCase();
  final args = (match.group(2) ?? '').trim();

  if (attachmentCount > 0 || contextAttachmentCount > 0) return null;

  if (commandName == 'compact' || commandName == 'compress') {
    return V4CompactCommand(displayText);
  }
  if (commandName != 'goal' && commandName != 'target') return null;
  if (args.isEmpty) return V4EmptyGoalCommand(displayText);

  final action = args.split(RegExp(r'\s+')).first.toLowerCase();
  if (action == 'resume') return V4ResumeGoalCommand(displayText);
  if (action == 'pause' || action == 'clear' || action == 'show') {
    return V4UnsupportedGoalCommand(action, displayText);
  }
  final objective = action == 'replace'
      ? args
          .replaceFirst(RegExp(r'^replace\s*', caseSensitive: false), '')
          .trim()
      : args;
  if (objective.isEmpty) return V4EmptyGoalCommand(displayText);
  return V4SendGoalCommand(objective, displayText);
}

/// Parses a selection side-chat command. Only the full text with no
/// attachments hits; args keep their inner whitespace and newlines. When
/// [enabledCommandNames] is given, a same-named CLI command wins and the App
/// does not consume it.
SelectionSideSlashCommand? parseSelectionSideSlashCommand(
  String content, {
  int attachmentCount = 0,
  int contextAttachmentCount = 0,
  List<String>? enabledCommandNames,
}) {
  if (attachmentCount > 0 || contextAttachmentCount > 0) return null;
  final displayText = content.trim();
  final match = RegExp(r'^\/(side|btw)(?:\s+([\s\S]*))?$', caseSensitive: false)
      .firstMatch(displayText);
  if (match == null) return null;
  final command = match.group(1)?.toLowerCase();
  final enabledNames = enabledCommandNames;
  if (enabledNames != null &&
      !enabledNames.any((name) =>
          name.trim().replaceAll(RegExp(r'^\/+'), '').toLowerCase() ==
          command)) {
    return null;
  }
  final text = (match.group(2) ?? '').trim();
  if (text.isEmpty || command == null) return null;
  return SelectionSideSlashCommand(command, text, displayText);
}

/// Queued goal text is wrapped as `/goal ...` unless it already is one.
String v4QueuedCommandText(String kind, String text) {
  if (kind != 'sendGoalCommand') return text;
  final trimmed = text.trim();
  if (trimmed.isEmpty) return text;
  return _goalCommandRe.hasMatch(trimmed) ? text : '/goal $trimmed';
}

String extractV4GoalObjective(String text) {
  final parsed =
      parseV4VisibleSlashCommand(v4QueuedCommandText('sendGoalCommand', text));
  return parsed is V4SendGoalCommand ? parsed.objective : text.trim();
}
