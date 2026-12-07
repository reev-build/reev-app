import 'dart:convert';
import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

Map<String, ToolCallRow> load() {
  final m = jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
      as Map<String, dynamic>;
  return m.map((k, v) =>
      MapEntry(k, ToolCallRow.fromJson((v as Map).cast<String, Object?>())));
}

void main() {
  const ctx = ToolContext(workspacePath: '/ws');
  final reg = ToolRendererRegistry();
  final rows = load();

  group('partial json', () {
    test('truncated string kept', () {
      final r = parsePartialJson('{"description":"Explore the rep');
      expect((r.value as Map)['description'], 'Explore the rep');
      expect(r.complete, false);
    });
    test('complete', () {
      final r = parsePartialJson('{"a":[1,2,{"b":true}],"c":null}');
      expect(r.complete, true);
      expect((r.value as Map)['a'], [
        1,
        2,
        {'b': true}
      ]);
    });
    test('incomplete key dropped, escapes', () {
      final r = parsePartialJson(r'{"a":"x\ny","bb');
      expect((r.value as Map), {'a': 'x\ny'});
    });
    test('unicode escape + arabic', () {
      final r = parsePartialJson('{"a":"\\u0041 مرحبا"}');
      expect((r.value as Map)['a'], 'A مرحبا');
    });
    test('fuzz: every prefix never throws', () {
      const full =
          '{"todos":[{"content":"a\\"b","status":"x"},{"n":-1.5e3}],"t":false}';
      for (var i = 0; i <= full.length; i++) {
        parsePartialJson(full.substring(0, i));
      }
      expect(parsePartialJson(full).complete, true);
    });
    test('garbage never throws', () {
      for (final g in ['', '}', '[[[', '{"a":', 'nul', '{"a":tru', '"\\u12']) {
        parsePartialJson(g);
      }
    });
  });

  group('decode', () {
    test('bad display dropped, row survives', () {
      final r = rows['bad_display']!;
      expect(r.toolName, 'Bash');
      expect(r.outputText, 'hi');
      final s = reg.build(r, ctx);
      expect(s.secondaryText, 'x');
    });
    test('status map', () {
      expect(cardStatusOf(ToolRowStatus.inputStreaming), CardStatus.pending);
      expect(cardStatusOf(ToolRowStatus.pendingApproval), CardStatus.pending);
      expect(cardStatusOf(ToolRowStatus.running), CardStatus.running);
      expect(cardStatusOf(ToolRowStatus.success), CardStatus.done);
      expect(cardStatusOf(ToolRowStatus.error), CardStatus.failed);
      expect(cardStatusOf(ToolRowStatus.cancelled), CardStatus.stopped);
    });
    test('identity', () {
      expect(familyOf('Bash'), ToolFamily.shell);
      expect(familyOf('mcp__a__b'), ToolFamily.mcp);
      expect(familyOf('mcp__node_repl__js'), ToolFamily.nodeRepl);
      expect(familyOf('Nope'), ToolFamily.unknown);
      expect(splitMcpName('mcp__gh__list__x'), ('gh', 'list__x'));
    });
  });

  group('specs', () {
    test('bash ok', () {
      final s = reg.build(rows['bash_ok']!, ctx);
      expect(s.kindLabel, 'Terminal');
      expect(s.secondaryText, 'ls -la');
      expect(s.status, CardStatus.done);
      expect(s.bodyText, 'a\nb');
    });
    test('bash nonzero exit is done, output starts with Exit code', () {
      final s = reg.build(rows['bash_fail']!, ctx);
      expect(s.status, CardStatus.done);
      expect(s.bodyText, contains('boom'));
      expect(s.bodyText, startsWith('Exit code 2'));
    });
    test('bash running uses preview and auto-opens', () {
      final s = reg.build(rows['bash_running']!, ctx);
      expect(s.status, CardStatus.running);
      expect(s.bodyText, 'running tests...');
      expect(s.isRunning, true);
      expect(s.kindLabel, 'Running');
    });
    test('read range + relative path', () {
      final s = reg.build(rows['read']!, ctx);
      expect(s.primaryText, 'main.ts');
      expect(s.canToggle, false);
      expect(s.hasBody, false);
      // Intent, not a snapshot: relative to the workspace, with the trailing
      // slash both file cards use. The absolute form ('/ws/src/') was the bug.
      expect(s.secondaryText, 'src/');
    });
    test('edit diff', () {
      final s = reg.build(rows['edit']!, ctx);
      expect(s.primaryText, 'a.dart');
      expect(s.diffCount, '+2 -1');
      expect((s.bodyData.first as DiffHunk).lines.length, 4);
    });
    test('todo count', () {
      final s = reg.build(rows['todo']!, ctx);
      expect(s.secondaryText, '1/2');
      expect(s.kindLabel, 'Todo');
      expect(s.bodyData.length, 2);
    });
    test('agent: no default type while streaming', () {
      final s = reg.build(rows['agent_streaming']!, ctx);
      expect(s.kindDetail, isNull);
      // A name still arriving keeps a marker: it is a prefix, not the name.
      expect(s.primaryText, 'Explore the rep…');
      final d = reg.build(rows['agent_done']!, ctx);
      // The reference's own default (agentHelpers.ts:12 @82a618d4
      // DEFAULT_AGENT_TYPE_LABEL), shown only when the input is complete and
      // still names no agent.
      expect(d.kindDetail, 'general-purpose');
      expect(d.summaryActionId, 't8');
    });
    test('mcp', () {
      final s = reg.build(rows['mcp']!, ctx);
      expect(s.kindDetail, 'Github');
      expect(s.primaryText, 'List issues');
    });
    test('unknown tool -> fallback with error', () {
      final s = reg.build(rows['unknown']!, ctx);
      expect(s.primaryText, 'BrandNewTool');
      expect(s.errorText, 'it broke');
      expect(s.status, CardStatus.failed);
    });
    test('arabic labels', () {
      final s = reg.build(
          rows['bash_ok']!, const ToolContext(l10n: ToolStrings('ar')));
      expect(s.kindLabel, 'الطرفية');
    });
    test('fuzz: every status x every tool name never throws, non-empty summary',
        () {
      final names = [
        'Bash',
        'Read',
        'Write',
        'Edit',
        'ApplyPatch',
        'Glob',
        'Grep',
        'WebFetch',
        'TodoWrite',
        'Agent',
        'Skill',
        'SendMessage',
        'TaskOutput',
        'TaskStop',
        'ExitPlanMode',
        'mcp__a__b',
        'js',
        'CreateWorkflow',
        'CronCreate',
        'Zzz',
        '',
        'ToolSearch',
      ];
      final inputs = <Object?>[
        null,
        'str',
        5,
        [],
        {},
        {'command': 5, 'todos': 'x', 'questions': 1}
      ];
      for (final n in names) {
        for (final st in ToolRowStatus.values) {
          for (final inp in inputs) {
            for (final disp in <Object?>[
              null,
              'x',
              {'kind': 'file_diff', 'structuredPatch': 'bad'},
              {'kind': 'bash', 'exitCode': 'a'}
            ]) {
              final row = ToolCallRow.fromJson({
                'toolCallId': 'id',
                'toolName': n,
                'status': st.name,
                'input': inp,
                'inputText':
                    st == ToolRowStatus.inputStreaming ? '{"a":' : null,
                'output': {'text': 'x', 'display': disp},
                'error': {'message': 'e'},
              });
              final s = reg.build(row, ctx);
              expect(s.kindLabel + s.primaryText, isNotEmpty);
            }
          }
        }
      }
    });
  });

  group('saved workflows', () {
    // ListSavedWorkflows answers with the list itself (saved_workflow_tools.rs:263-296), so the
    // card is a kind and a body. There is no primary to invent and no count to derive: the same
    // body can carry a second "- path: reason" list for files that would not read, so a count
    // would have to know where the first list ends.
    test('the wire name does not reach the row', () {
      final s = reg.build(rows['saved_workflows']!, ctx);
      // The reference's own word for a finished list: chatToolCallWorkflowListListed,
      // app_en.arb:24751.
      expect(s.kindLabel, 'Saved workflows');
      expect(s.kindDetail, isNull);
      expect(s.primaryText, '');
    });
    test('the body is the list', () {
      final s = reg.build(rows['saved_workflows']!, ctx);
      // Deliberate departure (2026-12-06): the body is a section so a row with a
      // display can draw one row per saved workflow. Without a display it is still
      // the tool's own lines, as they were.
      expect(s.bodyKind, BodyKind.sections);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, contains('- deploy (project): Ships the service'));
      expect(body, contains('When to use: at release time.'));
      expect(body, contains('Args: env (string, required).'));
      expect(body, contains('- review (global): Reviews a diff'));
    });
    test('the empty state is a sentence in the body, not a list of zero', () {
      final s = reg.build(rows['saved_workflows_empty']!, ctx);
      expect(s.kindDetail, isNull);
      // Deliberate departure (2026-12-06): this fixture row carries no display and
      // no meta list, so there is no count to claim and the summary line stays
      // empty; the tool's own empty sentence stays in the body.
      expect(s.primaryText, '');
      expect(s.bodyData.cast<List<String>>().single[1],
          startsWith('There are no saved workflows yet'));
    });
    test('unreadable files keep their own section', () {
      final s = reg.build(rows['saved_workflows_unreadable']!, ctx);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, contains('These saved files could not be read:'));
      expect(body, contains('/ws/.reev/workflows/broken.md'));
    });
    test('arabic kind, no wire name', () {
      final ar = reg.build(rows['saved_workflows']!,
          ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar')));
      expect(ar.kindLabel, 'مسارات العمل المحفوظة');
      expect(ar.kindDetail, isNull);
    });
  });

  group('model catalog', () {
    // ListModels answers inside its own envelope (catalog.rs:367-410): `<models count="N">`, one
    // line per model, `</models>`. The envelope is the tool's framing and the row used to draw it
    // as prose. The count now comes from the display's `models` list, not from the envelope's
    // attribute: a chip counted out of prose can disagree with the rows under it, and these
    // fixture rows carry no display, so there is no count. The marks inside the lines stay
    // exactly as written - meta carries `current` and `disabledReason` as fields, and that is
    // the path meant to replace them, not a regex here.
    test('the envelope leaves the body, and a row with no display has no count',
        () {
      final s = reg.build(rows['list_models']!, ctx);
      expect(s.kindDetail, isNull);
      // Deliberate departure (2026-12-06): the body is a section so a row with
      // a display can group by provider. Without a display it is still the
      // tool's own lines, envelope removed.
      expect(s.bodyKind, BodyKind.sections);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, isNot(contains('<models')));
      expect(body, isNot(contains('</models>')));
      expect(body, startsWith('openai/gpt-5'));
    });
    test('the marks inside the lines are untouched', () {
      final s = reg.build(rows['list_models']!, ctx);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, contains('[current]'));
      expect(body, contains('[disabled: no api key]'));
      expect(body, contains('levels: low,high (default low)'));
    });
    test('the empty host keeps its sentence', () {
      final s = reg.build(rows['list_models_empty']!, ctx);
      expect(s.kindDetail, isNull);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, startsWith('No models are configured on this host.'));
      expect(body, isNot(contains('<models')));
    });
    test('no envelope, no chip, body untouched', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 'lm-bad',
        'toolName': 'ListModels',
        'status': 'success',
        'input': <String, Object?> {},
        'output': {'text': 'ListModels returned an invalid result.'},
      });
      final s = reg.build(r, ctx);
      expect(s.kindDetail, isNull);
      expect(s.bodyData.cast<List<String>>().single[1],
          'ListModels returned an invalid result.');
    });
  });

  group('workflow run', () {
    // GetWorkflowRun answers with its own lines (workflow_runs.rs:154-232). The primary is the
    // run_id from the input - the contract makes it required - so nothing here reads the body:
    // not the id in "run <id>", not the name in "name: ...". Both are fields in the tool's meta,
    // and a card that scrapes prose today has to be un-taught tomorrow.
    // Deliberate departure (2026-12-06): with no display the body is still the
    // tool's lines, but it is now a section rather than a bare code body, so
    // the card can draw the run's own state when a display is present. The
    // lines themselves are unchanged.
    test('primary is the input run id, body is the lines', () {
      final s = reg.build(rows['get_workflow_run']!, ctx);
      expect(s.primaryText, 'run_7f3a');
      expect(s.bodyKind, BodyKind.sections);
      final body = s.bodyData.cast<List<String>>().single[1];
      expect(body, contains('status: waiting'));
      expect(body, contains('waiting at holes: h1 (deploy env)'));
      expect(body, contains('pending questions: none'));
    });
    test('an empty input leaves the primary empty rather than reading the body', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 'gwr-noinput',
        'toolName': 'GetWorkflowRun',
        'status': 'success',
        'input': <String, Object?> {},
        'output': {'text': 'run run_abc\nname: nightly-release\nstatus: waiting'},
      });
      final s = reg.build(r, ctx);
      expect(s.primaryText, '');
      expect(s.bodyData.cast<List<String>>().single[1], contains('run run_abc'));
    });
    test('a missing run keeps the id and says why, once', () {
      final s = reg.build(rows['get_workflow_run_missing']!, ctx);
      expect(s.primaryText, 'run_missing');
      expect(s.status, CardStatus.failed);
      // The reason is the body: the error block would draw the same string a second time under it.
      expect(s.bodyData.cast<List<String>>().single[1], contains('run_not_found'));
      expect(s.errorText, isNull);
    });
  });

  group('ls', () {
    // LS answers with a tree (search_tools.rs:449-528) and the row drew none of it: no body, no
    // toggle, one summary line. The tree is the answer, so it is the body.
    test('the tree is the body, the path is the primary', () {
      final s = reg.build(rows['ls_tree']!, ctx);
      expect(s.kindLabel, 'Search');
      expect(s.primaryText, 'packages/app');
      expect(s.bodyKind, BodyKind.code);
      expect(s.bodyText, startsWith('- /ws/packages/app/'));
      expect(s.bodyText, contains('    - main.dart'));
      expect(s.bodyText, contains('  - pubspec.yaml'));
    });
    test('the truncation note is in the body, not lost', () {
      final s = reg.build(rows['ls_truncated']!, ctx);
      expect(s.bodyText, contains('(truncated at 1000 entries'));
    });
    test('grep is untouched: still no body', () {
      final g = reg.build(
          ToolCallRow.fromJson({
            'toolCallId': 'g1',
            'toolName': 'Grep',
            'status': 'success',
            'input': {'pattern': 'login', 'path': '/ws/src'},
            'output': {'text': 'src/auth/login.ts:41: fn verify'},
          }),
          ctx);
      expect(g.bodyKind, BodyKind.none);
      expect(g.primaryText, contains('login'));
    });
  });

  group('partial arguments are not drawn as complete', () {
    ToolCallRow p(String name, String text) => ToolCallRow(
        toolCallId: 'p',
        toolName: name,
        status: ToolRowStatus.inputStreaming,
        inputText: text);
    test('edit states no count and no hunks while arriving', () {
      final s = reg.build(
          p('Edit', '{"file_path":"/ws/a.dart","old_string":"a'), ctx);
      expect(s.diffCount, isNull);
      expect(s.bodyKind, BodyKind.none);
      expect(s.bodyData, isEmpty);
    });
    test('todo states no count and no rows while arriving', () {
      final s = reg.build(
          p('TodoWrite', '{"todos":[{"content":"first item","status":"pen'),
          ctx);
      // The item already named is still the subject of the row, marked partial.
      expect(s.primaryText, 'first item…');
      expect(s.secondaryText, isNull);
      expect(s.bodyKind, BodyKind.none);
      expect(s.bodyData, isEmpty);
    });
    test('bash marks the command as still arriving', () {
      final s = reg.build(p('Bash', '{"command":"flutter test --rep'), ctx);
      expect(s.secondaryText, 'flutter test --rep…');
      expect(s.bodyData.single, 'flutter test --rep…');
    });
    // Negative control: the moment the arguments are whole, the same row states
    // the count. A fix that simply stopped counting would pass the tests above.
    test('complete arguments still count', () {
      final s = reg.build(
          p('TodoWrite',
              '{"todos":[{"content":"a","status":"pending"},{"content":"b","status":"completed"}]}'),
          ctx);
      expect(s.secondaryText, '1/2');
      expect(s.bodyKind, BodyKind.todo);
    });
  });

  group('both plan tools carry a plan', () {
    // The app draws PlanCard for ToolFamily.planGuidance only
    // (session_screen.dart:817), so exit-planmode on switchMode drew the plan
    // he was approving as a clipped markdown row.
    test('exit-planmode is plan guidance', () {
      expect(familyOf('ExitPlanMode'), ToolFamily.planGuidance);
      expect(familyOf('EnterPlanMode'), ToolFamily.planGuidance);
    });
    test('the plan he approves is the card body', () {
      final s = reg.build(rows['plan_exit']!, ctx);
      expect(s.bodyText, contains('Add the missing Arabic strings'));
    });
  });

  group('grouper', () {
    ToolCallRow r(String id, String name, [Map<String, Object?>? inp]) =>
        ToolCallRow(
            toolCallId: id,
            toolName: name,
            status: ToolRowStatus.success,
            input: inp ?? {});
    test('single row stays single', () {
      final g = groupRows([r('1', 'Read')]);
      expect(g.single, isA<SingleRow>());
    });
    test('two reads form explore group', () {
      final g = groupRows([r('1', 'Read'), r('2', 'Grep')]);
      expect(g.single, isA<RowGroup>());
      expect((g.single as RowGroup).kind, GroupKind.explore);
    });
    test('read-only shell joins explore, other shell is execute', () {
      final g = groupRows([
        r('1', 'Read'),
        r('2', 'Bash', {'command': 'ls src'}),
        r('3', 'Bash', {'command': 'npm i'}),
        r('4', 'Bash', {'command': 'npm t'})
      ]);
      expect(g.length, 2);
      expect((g[0] as RowGroup).kind, GroupKind.explore);
      expect((g[1] as RowGroup).kind, GroupKind.execute);
    });
    test('in progress only when visible tail of running segment', () {
      final rows = [r('1', 'Read'), r('2', 'Read'), r('3', 'TodoWrite')];
      expect(
          (groupRows(rows, segmentRunning: true).first as RowGroup).inProgress,
          false);
      final tail = [r('1', 'Read'), r('2', 'Read')];
      expect(
          (groupRows(tail, segmentRunning: true).single as RowGroup).inProgress,
          true);
      expect((groupRows(tail).single as RowGroup).inProgress, false);
    });
    test('changes group off by default, on when enabled', () {
      final rows = [r('1', 'Edit'), r('2', 'Write')];
      expect(groupRows(rows).every((e) => e is SingleRow), true);
      expect(
          groupRows(rows, settings: const GroupSettings(changes: true)).single,
          isA<RowGroup>());
    });
    test('group key anchors on first row', () {
      final g = groupRows([r('a', 'Read'), r('b', 'Read'), r('c', 'Read')])
          .single as RowGroup;
      expect(g.key, 'explore:a');
    });
    test('compound shell is execute not explore', () {
      final g = groupRows([
        r('1', 'Bash', {'command': 'cat a | rm b'}),
        r('2', 'Bash', {'command': 'ls'})
      ]);
      expect(g.length, 2);
    });
  });

  wireNameChipTests();
  dbWireNameChipTests();
  wireNamePrimaryTests();

  test('open state LRU bounded', () {
    final s = OpenStateStore(capacity: 3);
    for (var i = 0; i < 10; i++) {
      s.set('$i', true);
    }
    expect(s.length, 3);
    expect(s.get('0'), isNull);
    expect(s.get('9'), true);
  });
}

// The chip under a card's kind is a label, and a label is never the wire identifier. Three
// workflow tools reach the shared fallthrough in buildWorkflow, and each of them used to print
// its own Rust type name there ("SaveWorkflow"), in English, on a card in either language. The
// chip is empty for them now and this test keeps it empty: a wire name coming back is a defect
// whether or not the row otherwise looks fine.
void wireNameChipTests() {
  const ctx = ToolContext(l10n: ToolStrings('en'));
  const ar = ToolContext(l10n: ToolStrings('ar'));
  final reg = ToolRendererRegistry();
  for (final tool in ['SaveWorkflow', 'AmendWorkflow', 'EvalWorkflowSnippet']) {
    test('$tool does not print its wire name in the chip', () {
      for (final c in [ctx, ar]) {
        final r = ToolCallRow.fromJson({
          'toolCallId': 'w1',
          'toolName': tool,
          'status': 'success',
          'input': {'name': 'nightly'},
          'output': {'text': 'saved'},
        });
        final s = reg.build(r, c);
        expect(s.kindDetail, isNull);
        expect(s.primaryText, 'nightly');
      }
    });
  }
}

// The Db family prints its wire name in the chip for the same reason the workflow fallthrough
// did, and the same fix applies: `DbQuery` is an identifier, not a label. Seven tools carry an
// operation in the switch and DbRules falls through to an empty summary, so all eight are
// asserted - the one with no summary is exactly the row where a wire name would be the only
// thing on the chip.
void dbWireNameChipTests() {
  const ctx = ToolContext(l10n: ToolStrings('en'));
  const ar = ToolContext(l10n: ToolStrings('ar'));
  final reg = ToolRendererRegistry();
  const tools = ['DbQuery', 'DbSchema', 'DbSearch', 'DbProfile', 'DbLookup', 'DbRelation',
    'DbStatus', 'DbRules'];
  for (final tool in tools) {
    test('$tool does not print its wire name in the chip', () {
      for (final c in [ctx, ar]) {
        final r = ToolCallRow.fromJson({
          'toolCallId': 'd1',
          'toolName': tool,
          'status': 'success',
          'input': {'sql': 'select 1', 'scope': 'main', 'entityType': 'order'},
          'output': {'text': 'ok'},
        });
        final s = reg.build(r, c);
        expect(s.kindDetail, isNull);
        expect(s.kindLabel, isNotEmpty);
      }
    });
  }
}

// Two rows printed a wire identifier in the primary rather than the chip, so the chip sweep
// missed them: SubmitResult with no result yet fell back to the literal "submit_result", and the
// MCP proxy card printed "Deferredtoolcall" when its display carried no tool name. Both are the
// same defect - an identifier where a person reads - and neither needed a new word: the kind
// already says what a result row is doing, and the proxied tool's name is in the input the
// contract requires.
void wireNamePrimaryTests() {
  const ctx = ToolContext(l10n: ToolStrings('en'));
  const ar = ToolContext(l10n: ToolStrings('ar'));
  final reg = ToolRendererRegistry();
  for (final c in [ctx, ar]) {
    test('SubmitResult with no result says nothing, not "submit_result"', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 's1',
        'toolName': 'SubmitResult',
        'status': 'running',
        'input': <String, Object?>{},
      });
      final s = reg.build(r, c);
      expect(s.primaryText, '');
      expect(s.kindLabel, isNotEmpty);
    });

    test('SubmitResult with a result still summarises it', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 's2',
        'toolName': 'SubmitResult',
        'status': 'success',
        'input': {'result': 'the answer'},
      });
      expect(reg.build(r, c).primaryText, 'the answer');
    });

    test('DeferredToolCall names the tool it proxied, not itself', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 'm1',
        'toolName': 'DeferredToolCall',
        'status': 'success',
        'input': {'name': 'linear_create_issue', 'input': {'title': 'x'}},
        'output': {'text': 'ok'},
      });
      final s = reg.build(r, c);
      expect(s.primaryText.toLowerCase(), contains('linear'));
      expect(s.primaryText.toLowerCase(), isNot(contains('deferred')));
    });

    test('DeferredToolCall with no name in the input says nothing', () {
      final r = ToolCallRow.fromJson({
        'toolCallId': 'm2',
        'toolName': 'DeferredToolCall',
        'status': 'success',
        'input': <String, Object?>{},
        'output': {'text': 'ok'},
      });
      final s = reg.build(r, c);
      expect(s.primaryText.toLowerCase(), isNot(contains('deferred')));
      expect(s.primaryText, '');
    });
  }
}

// appended: turn-group duration formatter (port of lib/workDuration.ts)
void durationTests() {}
