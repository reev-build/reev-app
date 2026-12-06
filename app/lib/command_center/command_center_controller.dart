// The command centre's state: one query, one scope, and the four kinds of
// result the reference shows. It calls the sources that the scope actually
// needs and nothing else, so opening it costs one commands call and one changes
// call, and typing costs a sessions+messages pair or a files call.
//
// Every failure is its own flag rather than an empty list: "the file search
// failed" and "no file matches" are different answers, and a command centre that
// confuses them tells a user their file does not exist.
import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:reev_composer/reev_composer.dart' show FileHit;
import 'package:reev_settings/reev_settings.dart' show CommandItem;

import 'command_center_history.dart';
import 'command_center_model.dart';

/// Where the command centre's results come from. Each method maps to a host call
/// the app already makes: `host/commands/listAll`, the search channel's
/// `sessions`/`messages`, `host/file/searchWorkspaceFiles`, and the working tree
/// through `host/git/getChanges`.
abstract class CommandCenterSource {
  Future<List<CommandItem>> commands();

  Future<List<CcSession>> sessions(String query);

  Future<List<CcMessage>> messages(String query);

  Future<List<FileHit>> files(String query);

  /// The working tree, plus the latest turn when the caller can supply it. There
  /// is no cross-turn aggregate on the host, and this does not invent one.
  Future<List<CcChange>> recentChanges();
}

enum CcPhase { idle, loading, results }

class CommandCenterController extends ChangeNotifier {
  CommandCenterController({
    required CommandCenterSource source,
    required CommandCenterHistory history,
    required Timer Function(Duration, void Function()) timerFactory,
    Duration debounce = const Duration(milliseconds: 200),
  })  : _source = source,
        _history = history,
        _timerFactory = timerFactory,
        _debounce = debounce;

  final CommandCenterSource _source;
  final CommandCenterHistory _history;
  final Timer Function(Duration, void Function()) _timerFactory;
  final Duration _debounce;

  Timer? _timer;
  int _generation = 0;
  bool _disposed = false;

  String _query = '';
  CommandScope _scope = CommandScope.all;
  CcPhase _phase = CcPhase.idle;

  List<CcHistoryEntry> _historyRows = const <CcHistoryEntry>[];
  List<CommandItem> _commands = const <CommandItem>[];
  List<CcSession> _sessions = const <CcSession>[];
  List<CcMessage> _messages = const <CcMessage>[];
  List<FileHit> _files = const <FileHit>[];
  List<CcChange> _changes = const <CcChange>[];

  bool _commandsLoaded = false;
  bool _changesLoaded = false;
  bool _conversationsFailed = false;
  bool _filesFailed = false;
  bool _commandsFailed = false;
  bool _changesFailed = false;

  String get query => _query;
  CommandScope get scope => _scope;
  CcPhase get phase => _phase;
  List<CcHistoryEntry> get historyRows => _historyRows;
  bool get conversationsFailed => _conversationsFailed;
  bool get filesFailed => _filesFailed;
  bool get commandsFailed => _commandsFailed;
  bool get changesFailed => _changesFailed;

  /// The rows to render, already ordered by the model. Empty when the query is
  /// empty and nothing has loaded yet, which is the "still opening" state.
  List<(CcSection, List<CcRow>)> get sections => buildSections(
        scope: _scope,
        query: _query,
        history: [
          for (final e in _historyRows)
            if (_scope == CommandScope.all || e.scope == _scope)
              CcHistoryRow(query: e.query, scope: e.scope),
        ],
        commands: [for (final c in matchCommands(_commands, _query)) CcCommandRow(c)],
        sessions: [for (final s in _sessions) CcSessionRow(s)],
        messages: [for (final m in _messages) CcMessageRow(m)],
        files: [for (final f in _files) CcFileRow(CcFile(f))],
        changes: [for (final c in _changes) CcChangeRow(c)],
      );

  bool get isEmpty => sections.isEmpty;

  /// Called when the dialog opens: history, commands and the working tree, which
  /// is everything an empty query can show.
  Future<void> open() async {
    _historyRows = _history.read();
    _notify();
    await _run();
  }

  void updateQuery(String q) {
    if (q == _query) return;
    _query = q;
    _timer?.cancel();
    _timer = _timerFactory(_debounce, () => unawaited(_run()));
    _notify();
  }

  void setScope(CommandScope scope) {
    if (scope == _scope) return;
    _scope = scope;
    _timer?.cancel();
    unawaited(_run());
    _notify();
  }

  /// Records what the user searched. Called when they open a result or press
  /// enter: a history of every keystroke is not history.
  void rememberQuery() {
    _history.push(_query, _scope);
    _historyRows = _history.read();
    _notify();
  }

  void clearHistory() {
    _history.clear();
    _historyRows = const <CcHistoryEntry>[];
    _notify();
  }

  /// Replaces the query without the debounce, for a history row tapped by the user.
  void restore(String query, CommandScope scope) {
    _query = query;
    _scope = scope;
    _timer?.cancel();
    unawaited(_run());
    _notify();
  }

  Future<void> _run() async {
    final generation = ++_generation;
    final typed = _query.trim().isNotEmpty;
    _phase = CcPhase.loading;
    _notify();

    final wantCommands = scopeWants(_scope, CcSection.commands);
    final wantConversations = scopeWants(_scope, CcSection.conversations) && typed;
    final wantFiles = scopeWants(_scope, CcSection.files) && typed;
    final wantChanges = scopeWants(_scope, CcSection.changes);

    final commandsFuture = wantCommands && !_commandsLoaded ? _loadCommands() : null;
    final changesFuture = wantChanges && !_changesLoaded ? _loadChanges() : null;
    final conversationsFuture = wantConversations ? _loadConversations(generation) : null;
    final filesFuture = wantFiles ? _loadFiles(generation) : null;

    await Future.wait<void>(<Future<void>>[
      if (commandsFuture != null) commandsFuture,
      if (changesFuture != null) changesFuture,
      if (conversationsFuture != null) conversationsFuture,
      if (filesFuture != null) filesFuture,
    ]);

    if (_disposed || generation != _generation) return;
    _phase = CcPhase.results;
    _notify();
  }

  Future<void> _loadCommands() async {
    try {
      _commands = await _source.commands();
      _commandsLoaded = true;
      _commandsFailed = false;
    } catch (_) {
      _commandsFailed = true;
    }
  }

  Future<void> _loadChanges() async {
    try {
      _changes = await _source.recentChanges();
      _changesLoaded = true;
      _changesFailed = false;
    } catch (_) {
      _changesFailed = true;
    }
  }

  Future<void> _loadConversations(int generation) async {
    final query = _query;
    try {
      final both = await Future.wait<Object?>(<Future<Object?>>[
        _source.sessions(query),
        _source.messages(query),
      ]);
      // A slower answer for an older query must not replace a newer one.
      if (_disposed || generation != _generation) return;
      _sessions = (both[0] as List<CcSession>?) ?? const <CcSession>[];
      _messages = (both[1] as List<CcMessage>?) ?? const <CcMessage>[];
      _conversationsFailed = false;
    } catch (_) {
      if (_disposed || generation != _generation) return;
      // One failing side must not blank the other, but it must be visible.
      _conversationsFailed = true;
    }
  }

  Future<void> _loadFiles(int generation) async {
    final query = _query;
    try {
      final files = await _source.files(query);
      if (_disposed || generation != _generation) return;
      _files = files;
      _filesFailed = false;
    } catch (_) {
      if (_disposed || generation != _generation) return;
      _filesFailed = true;
    }
  }

  void _notify() {
    if (_disposed) return;
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _timer?.cancel();
    _timer = null;
    super.dispose();
  }
}
