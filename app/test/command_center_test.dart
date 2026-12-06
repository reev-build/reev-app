// The command centre's logic: command filtering, section order, per-workspace
// history, and which source calls a scope makes. The dialog's widget layer is
// not covered here - there is no dialog harness yet - so these are the
// assertions that keep it from being wrong in a way a screenshot would not show.
import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/command_center/command_center_controller.dart';
import 'package:reev_app/command_center/command_center_history.dart';
import 'package:reev_app/command_center/command_center_model.dart';
import 'package:reev_composer/reev_composer.dart' show FileHit;
import 'package:reev_settings/reev_settings.dart' show CommandItem;
import 'package:reev_state/reev_state.dart' show MemoryKvStore, ThrowingKvStore;

CommandItem _cmd(String name, {String? description, bool enabled = true}) =>
    CommandItem(name: name, description: description, enabled: enabled);

/// Completes on demand, so debounce and stale-answer ordering can be exercised.
class _Source implements CommandCenterSource {
  _Source();

  int commandsCalls = 0;
  int changesCalls = 0;
  final List<String> sessionQueries = <String>[];
  final List<String> messageQueries = <String>[];
  final List<String> fileQueries = <String>[];

  List<CommandItem> commandList = <CommandItem>[_cmd('review', description: 'Review the diff')];
  List<CcSession> sessionList = const <CcSession>[];
  List<CcMessage> messageList = const <CcMessage>[];
  List<FileHit> fileList = const <FileHit>[];
  List<CcChange> changeList = const <CcChange>[];
  bool filesFail = false;

  @override
  Future<List<CommandItem>> commands() async {
    commandsCalls++;
    return commandList;
  }

  @override
  Future<List<CcSession>> sessions(String query) async {
    sessionQueries.add(query);
    return sessionList;
  }

  @override
  Future<List<CcMessage>> messages(String query) async {
    messageQueries.add(query);
    return messageList;
  }

  @override
  Future<List<FileHit>> files(String query) async {
    fileQueries.add(query);
    if (filesFail) throw StateError('file search failed');
    return fileList;
  }

  @override
  Future<List<CcChange>> recentChanges() async {
    changesCalls++;
    return changeList;
  }
}

void main() {
  group('matchCommands', () {
    test('name matches come before description matches, each in order', () {
      final all = <CommandItem>[
        _cmd('deploy', description: 'ship it'),
        _cmd('review', description: 'deploy notes'),
        _cmd('rollback', description: 'undo a deploy'),
      ];

      final hits = matchCommands(all, 'deploy');

      expect(hits.map((c) => c.name).toList(), <String>['deploy', 'review', 'rollback']);
    });

    test('an empty query keeps every enabled command and drops the disabled ones', () {
      final all = <CommandItem>[_cmd('a'), _cmd('b', enabled: false)];

      expect(matchCommands(all, '   ').map((c) => c.name).toList(), <String>['a']);
    });

    test('matching ignores case and never matches a command twice', () {
      final all = <CommandItem>[_cmd('Deploy', description: 'deploy the app')];

      expect(matchCommands(all, 'DEPLOY').length, 1);
    });
  });

  group('buildSections', () {
    test('history is a prompt, not a result: it disappears once something is typed', () {
      final empty = buildSections(
        scope: CommandScope.all,
        query: '',
        history: [const CcHistoryRow(query: 'payment', scope: CommandScope.all)],
        commands: const [],
        sessions: const [],
        messages: const [],
        files: const [],
        changes: const [],
      );
      expect(empty.map((s) => s.$1).toList(), <CcSection>[CcSection.history]);

      final typed = buildSections(
        scope: CommandScope.all,
        query: 'pay',
        history: [const CcHistoryRow(query: 'payment', scope: CommandScope.all)],
        commands: const [],
        sessions: const [],
        messages: const [],
        files: const [],
        changes: const [],
      );
      expect(typed, isEmpty, reason: 'nothing matched, and history is not a match');
    });

    test('a scope shows only its own section', () {
      final sections = buildSections(
        scope: CommandScope.files,
        query: 'main',
        history: const [],
        commands: [const CcCommandRow(CommandItem(name: 'review'))],
        sessions: const [],
        messages: const [],
        files: [CcFileRow(CcFile(FileHit('lib/main.dart')))],
        changes: const [],
      );

      expect(sections.map((s) => s.$1).toList(), <CcSection>[CcSection.files]);
      expect(sections.single.$2.single, isA<CcFileRow>());
    });

    test('the order is commands, conversations, files, changes', () {
      final sections = buildSections(
        scope: CommandScope.all,
        query: 'x',
        history: const [],
        commands: [const CcCommandRow(CommandItem(name: 'x'))],
        sessions: const [CcSessionRow(CcSession(sessionId: 's1', title: 'x'))],
        messages: const [],
        files: [CcFileRow(CcFile(FileHit('x.txt')))],
        changes: const [CcChangeRow(CcChange(path: 'x.txt', status: 'M', staged: false))],
      );

      expect(sections.map((s) => s.$1).toList(),
          <CcSection>[CcSection.commands, CcSection.conversations, CcSection.files, CcSection.changes]);
    });
  });

  group('CommandCenterHistory', () {
    test('keeps one entry per query and scope, newest first', () {
      final h = CommandCenterHistory(MemoryKvStore(), workspacePath: '/w');

      h.push('payment', CommandScope.all);
      h.push('parser', CommandScope.all);
      h.push('payment', CommandScope.all);

      expect(h.read().map((e) => e.query).toList(), <String>['payment', 'parser']);
    });

    test('the same query under another scope is a different entry', () {
      final h = CommandCenterHistory(MemoryKvStore(), workspacePath: '/w');

      h.push('main', CommandScope.all);
      h.push('main', CommandScope.files);

      expect(h.read().length, 2);
    });

    test('is per workspace and clears', () {
      final kv = MemoryKvStore();
      final a = CommandCenterHistory(kv, workspacePath: '/a');
      final b = CommandCenterHistory(kv, workspacePath: '/b');

      a.push('only in a', CommandScope.all);

      expect(b.read(), isEmpty);
      a.clear();
      expect(a.read(), isEmpty);
    });

    test('is capped, so opening the box does not read a thousand queries', () {
      final h = CommandCenterHistory(MemoryKvStore(), workspacePath: '/w');

      for (var i = 0; i < CommandCenterHistory.limit + 5; i++) {
        h.push('q$i', CommandScope.all);
      }

      expect(h.read().length, CommandCenterHistory.limit);
      expect(h.read().first.query, 'q${CommandCenterHistory.limit + 4}');
    });

    test('a corrupt or unwritable store is not an error the user sees', () {
      final kv = MemoryKvStore()..setItem('commandCenter.history./w', '{not json');
      expect(CommandCenterHistory(kv, workspacePath: '/w').read(), isEmpty);

      final throwing = ThrowingKvStore();
      expect(() => CommandCenterHistory(throwing, workspacePath: '/w').push('q', CommandScope.all),
          returnsNormally);
    });
  });

  group('CommandCenterController', () {
    test('opening loads commands, changes and history but asks no query', () async {
      final source = _Source();
      final c = CommandCenterController(
        source: source,
        history: CommandCenterHistory(MemoryKvStore(), workspacePath: '/w'),
        timerFactory: (d, f) => Timer(d, f),
        debounce: Duration.zero,
      );

      await c.open();

      expect(source.commandsCalls, 1);
      expect(source.changesCalls, 1);
      expect(source.sessionQueries, isEmpty);
      expect(source.fileQueries, isEmpty);
      expect(c.phase, CcPhase.results);
    });

    test('the commands scope never calls the file search', () async {
      final source = _Source();
      final c = CommandCenterController(
        source: source,
        history: CommandCenterHistory(MemoryKvStore(), workspacePath: '/w'),
        timerFactory: (d, f) => Timer(d, f),
        debounce: Duration.zero,
      );
      await c.open();

      c.setScope(CommandScope.commands);
      c.updateQuery('review');
      await pumpEventQueue();

      expect(source.fileQueries, isEmpty);
      expect(source.sessionQueries, isEmpty);
    });

    test('a failed file search is a failure, not an empty list', () async {
      final source = _Source()..filesFail = true;
      final c = CommandCenterController(
        source: source,
        history: CommandCenterHistory(MemoryKvStore(), workspacePath: '/w'),
        timerFactory: (d, f) => Timer(d, f),
        debounce: Duration.zero,
      );
      await c.open();

      c.setScope(CommandScope.files);
      c.updateQuery('main');
      await pumpEventQueue();

      expect(c.filesFailed, isTrue);
      expect(c.isEmpty, isTrue, reason: 'no rows, but the reason is on the flag');
    });

    test('remembering a query writes history and nothing else', () async {
      final kv = MemoryKvStore();
      final c = CommandCenterController(
        source: _Source(),
        history: CommandCenterHistory(kv, workspacePath: '/w'),
        timerFactory: (d, f) => Timer(d, f),
        debounce: Duration.zero,
      );
      await c.open();

      c.updateQuery('payment');
      c.rememberQuery();

      expect(CommandCenterHistory(kv, workspacePath: '/w').read().single.query, 'payment');
      expect(c.historyRows.single.query, 'payment');
    });
  });
}
