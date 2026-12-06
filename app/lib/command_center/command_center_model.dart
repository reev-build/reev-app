// The command centre's data model: what a row is, how commands are filtered, and
// the order the sections appear in. Everything here is pure, so the dialog's
// ordering and filtering are testable without a widget tree.
//
// The reference (CommandCenterDialog.tsx) filters commands client-side, sends the
// query to conversations and files, and groups the results. Its scope prefixes
// typed into the query are out of v1: the tab is the only scope input here.
import 'package:reev_composer/reev_composer.dart' show FileHit;
import 'package:reev_settings/reev_settings.dart' show CommandItem;

/// Which part of the command centre is being shown.
enum CommandScope { all, commands, conversations, files }

/// One section of the result list.
enum CcSection { history, commands, conversations, files, changes }

/// A conversation title hit.
class CcSession {
  const CcSession({required this.sessionId, required this.title, this.project});

  final String sessionId;
  final String title;
  final String? project;
}

/// A message hit, with the index's own snippet around the match.
class CcMessage {
  const CcMessage({
    required this.sessionId,
    required this.sessionTitle,
    required this.snippet,
  });

  final String sessionId;
  final String sessionTitle;
  final String snippet;
}

/// One file the workspace search returned.
class CcFile {
  const CcFile(this.file);

  final FileHit file;

  String get path => file.path;
  String get name => file.name;
  bool get isDirectory => file.isDirectory;
}

/// One file the working tree reports as changed, from `host/git/getChanges`.
class CcChange {
  const CcChange({required this.path, required this.status, required this.staged});

  final String path;
  final String status;

  /// Staged and unstaged are two calls; a path can appear in both.
  final bool staged;
}

/// A row the dialog renders. One type per section keeps the widget a switch
/// over the row rather than a switch over loose maps.
sealed class CcRow {
  const CcRow();
}

class CcHistoryRow extends CcRow {
  const CcHistoryRow({required this.query, required this.scope});

  final String query;
  final CommandScope scope;
}

class CcCommandRow extends CcRow {
  const CcCommandRow(this.command);

  final CommandItem command;
}

class CcSessionRow extends CcRow {
  const CcSessionRow(this.session);

  final CcSession session;
}

class CcMessageRow extends CcRow {
  const CcMessageRow(this.message);

  final CcMessage message;
}

class CcFileRow extends CcRow {
  const CcFileRow(this.file);

  final CcFile file;
}

class CcChangeRow extends CcRow {
  const CcChangeRow(this.change);

  final CcChange change;
}

/// Commands filtered client-side, the way the reference does it: a name match
/// first, then a description match, each keeping its order. A disabled command
/// is not offered - the slash panel is where it can be turned back on.
List<CommandItem> matchCommands(List<CommandItem> all, String query) {
  final q = query.trim().toLowerCase();
  final live = [for (final c in all) if (c.enabled) c];
  if (q.isEmpty) return live;
  final byName = <CommandItem>[];
  final byDescription = <CommandItem>[];
  for (final c in live) {
    if (c.name.toLowerCase().contains(q)) {
      byName.add(c);
    } else if ((c.description ?? '').toLowerCase().contains(q)) {
      byDescription.add(c);
    }
  }
  return [...byName, ...byDescription];
}

/// Whether a scope asks for a section. `all` asks for every one of them.
bool scopeWants(CommandScope scope, CcSection section) {
  if (section == CcSection.history || section == CcSection.changes) {
    return scope == CommandScope.all;
  }
  switch (scope) {
    case CommandScope.all:
      return true;
    case CommandScope.commands:
      return section == CcSection.commands;
    case CommandScope.conversations:
      return section == CcSection.conversations;
    case CommandScope.files:
      return section == CcSection.files;
  }
  return false;
}

/// The sections to render, in the order the reference shows them: history first
/// (it is the only thing there when nothing is typed), then commands, then
/// conversations, then files, then the working tree.
///
/// A section with no rows is left out, except when the query is empty and the
/// list would otherwise be blank - the caller decides what to say then.
List<(CcSection, List<CcRow>)> buildSections({
  required CommandScope scope,
  required String query,
  required List<CcHistoryRow> history,
  required List<CcCommandRow> commands,
  required List<CcSessionRow> sessions,
  required List<CcMessageRow> messages,
  required List<CcFileRow> files,
  required List<CcChangeRow> changes,
}) {
  final typed = query.trim().isNotEmpty;
  final out = <(CcSection, List<CcRow>)>[];
  void add(CcSection section, List<CcRow> rows) {
    if (!scopeWants(scope, section)) return;
    if (rows.isEmpty) return;
    out.add((section, rows));
  }

  // History is a prompt, not a result: it only makes sense before typing.
  if (!typed) add(CcSection.history, List<CcRow>.from(history));
  add(CcSection.commands, List<CcRow>.from(commands));
  add(CcSection.conversations, <CcRow>[...sessions, ...messages]);
  add(CcSection.files, List<CcRow>.from(files));
  // The working tree is what "recent changes" means here: the reference's
  // per-turn aggregate does not exist yet, so this is git plus nothing invented.
  add(CcSection.changes, List<CcRow>.from(changes));
  return out;
}
