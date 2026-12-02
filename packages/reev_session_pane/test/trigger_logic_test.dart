// Pure-logic tests for the pane T ports: trigger detection, fuzzy search,
// panel routing, mention markdown, and v4 slash command parsing.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

MentionItem _item(String label,
        {MentionCategory category = MentionCategory.files,
        String? value,
        String description = '',
        String? kind,
        List<String>? keywords}) =>
    MentionItem(
        id: '$category:$label',
        category: category,
        label: label,
        description: description,
        value: value ?? label,
        markdown: label,
        keywords: keywords,
        data: kind == null ? null : MentionItemData(kind: kind));

void main() {
  group('extractActivePromptInputTrigger', () {
    test('detects @ # \$ / at start or after whitespace', () {
      expect(extractActivePromptInputTrigger('@')!.trigger, '@');
      expect(extractActivePromptInputTrigger('@foo')!.query, 'foo');
      expect(extractActivePromptInputTrigger('hello #sess')!.trigger, '#');
      expect(extractActivePromptInputTrigger('x \$sk')!.trigger, r'$');
      expect(extractActivePromptInputTrigger('/comp')!.trigger, '/');
      expect(extractActivePromptInputTrigger('a b /')!.query, '');
    });
    test('normalizes yen triggers to \$', () {
      expect(extractActivePromptInputTrigger('¥')!.trigger, r'$');
      expect(extractActivePromptInputTrigger('￥code')!.trigger, r'$');
      expect(extractActivePromptInputTrigger('￥code')!.query, 'code');
    });
    test('trigger mid-word is not a token', () {
      expect(extractActivePromptInputTrigger('email@exa'), isNull);
      expect(extractActivePromptInputTrigger('a#b'), isNull);
    });
    test('whitespace ends the token', () {
      expect(extractActivePromptInputTrigger('@foo '), isNull);
      expect(extractActivePromptInputTrigger('@foo bar'), isNull);
    });
    test('query can contain path separators and trigger chars', () {
      final t = extractActivePromptInputTrigger('@src/main')!;
      expect(t.trigger, '@');
      expect(t.query, 'src/main');
    });
    test('later trigger after whitespace wins', () {
      final t = extractActivePromptInputTrigger('@done /com')!;
      expect(t.trigger, '/');
      expect(t.query, 'com');
    });
    test('empty and plain text give null', () {
      expect(extractActivePromptInputTrigger(''), isNull);
      expect(extractActivePromptInputTrigger('plain'), isNull);
    });
  });

  group('trigger signature', () {
    test('same trigger+query share a signature; anything else differs', () {
      final a = extractActivePromptInputTrigger('@fo')!;
      final b = extractActivePromptInputTrigger('x @fo')!;
      expect(getPromptInputTriggerSignature(a),
          getPromptInputTriggerSignature(b));
      expect(getPromptInputTriggerSignature(a),
          isNot(getPromptInputTriggerSignature(extractActivePromptInputTrigger('@fo/')!)));
      expect(getPromptInputTriggerSignature(a),
          isNot(getPromptInputTriggerSignature(extractActivePromptInputTrigger('#fo')!)));
      expect(getPromptInputTriggerSignature(null), '');
    });
  });

  group('getActivePromptInputTokenTailLength', () {
    final trig = extractActivePromptInputTrigger('@da')!;
    test('swallows a candidate that starts right after the caret', () {
      expect(getActivePromptInputTokenTailLength(trig, 'dart', ['dart']), 4);
      // longest candidate wins
      expect(getActivePromptInputTokenTailLength(trig, 'dartx', ['dart', 'dartx']), 5);
    });
    test('otherwise swallows the non-whitespace run', () {
      expect(getActivePromptInputTokenTailLength(trig, 'rt rest', ['dart']), 2);
      expect(getActivePromptInputTokenTailLength(trig, ' rest', ['dart']), 0);
      expect(getActivePromptInputTokenTailLength(trig, '', ['dart']), 0);
    });
  });

  group('mention panel navigation', () {
    List<MentionItem> items(int n, {Set<int> disabled = const {}}) => [
          for (var i = 0; i < n; i++)
            MentionItem(
                id: '$i',
                category: MentionCategory.files,
                label: 'i$i',
                description: '',
                value: 'i$i',
                markdown: 'i$i',
                disabled: disabled.contains(i)),
        ];
    test('wraps around both ends', () {
      expect(getWrappedMentionIndex(0, -1, 3), 2);
      expect(getWrappedMentionIndex(2, 1, 3), 0);
      expect(getWrappedMentionIndex(1, 1, 3), 2);
      expect(getWrappedMentionIndex(0, 1, 0), 0);
    });
    test('skips disabled rows, stays put when all disabled', () {
      final it = items(4, disabled: {1, 2});
      expect(getNextEnabledMentionIndex(0, 1, it), 3);
      expect(getNextEnabledMentionIndex(3, -1, it), 0);
      final all = items(2, disabled: {0, 1});
      expect(getNextEnabledMentionIndex(0, 1, all), 0);
    });
    test('coerce moves off disabled rows to the first enabled', () {
      final it = items(3, disabled: {0});
      expect(coerceEnabledMentionIndex(0, it), 1);
      expect(coerceEnabledMentionIndex(2, it), 2);
      expect(coerceEnabledMentionIndex(9, it), 2);
      expect(coerceEnabledMentionIndex(0, const []), 0);
    });
  });

  group('scoreFuzzyMatch', () {
    test('prefix beats substring beats subsequence', () {
      expect(scoreFuzzyMatch('foobar', 'foo'), 3); // length diff
      expect(scoreFuzzyMatch('xxfoobar', 'foo'), 102);
      expect(scoreFuzzyMatch('fXoXobar', 'foo'), greaterThanOrEqualTo(200));
      expect(scoreFuzzyMatch('bar', 'foo'), isNull);
    });
    test('empty query matches everything at 0; empty text never matches', () {
      expect(scoreFuzzyMatch('abc', ''), 0);
      expect(scoreFuzzyMatch('', 'a'), isNull);
    });
    test('Han queries only get prefix/substring, never subsequence', () {
      expect(scoreFuzzyMatch('浏览器操作', '浏器'), isNull); // non-contiguous
      expect(scoreFuzzyMatch('浏览器操作', '浏览'), 3); // prefix: len diff
      expect(scoreFuzzyMatch('操作浏览器', '浏览'), 102);
    });
    test('case and surrounding whitespace are ignored', () {
      expect(scoreFuzzyMatch('  FooBar ', 'foob'), 2);
    });
  });

  group('filterMentionItemsWithOptions', () {
    test('empty query keeps order with directories last, capped', () {
      final items = [
        _item('a', kind: 'directory'),
        _item('b'),
        _item('c', kind: 'directory'),
        _item('d'),
      ];
      final out = filterMentionItemsWithOptions(items, '');
      expect(out.map((i) => i.label), ['b', 'd', 'a', 'c']);
    });
    test('requireQuery returns nothing for an empty query', () {
      expect(filterMentionItemsWithOptions([_item('a')], '', requireQuery: true),
          isEmpty);
    });
    test('label beats value(+25) beats description(+100) beats keyword(+300)',
        () {
      final items = [
        _item('zzz', description: 'foo'), // 100-ish
        _item('xyz', value: 'foo'), // 25-ish
        _item('foo'), // prefix, best
        _item('qqq', keywords: ['foo']), // 300-ish
      ];
      final out = filterMentionItemsWithOptions(items, 'foo');
      expect(out.first.label, 'foo');
      expect(out.map((i) => i.label), containsAll(['zzz', 'xyz', 'qqq']));
      expect(out.indexWhere((i) => i.label == 'xyz'),
          lessThan(out.indexWhere((i) => i.label == 'zzz')));
      expect(out.indexWhere((i) => i.label == 'zzz'),
          lessThan(out.indexWhere((i) => i.label == 'qqq')));
    });
    test('plugin descriptions are display-only (no description match)', () {
      final items = [
        _item('plug', category: MentionCategory.plugins, description: 'needle'),
      ];
      expect(filterMentionItemsWithOptions(items, 'needle'), isEmpty);
      // but non-plugin descriptions do match
      final files = [_item('f', description: 'needle')];
      expect(filterMentionItemsWithOptions(files, 'needle'), hasLength(1));
    });
    test('limit applies', () {
      final items = [for (var i = 0; i < 20; i++) _item('m$i')];
      expect(filterMentionItemsWithOptions(items, 'm', limit: 5), hasLength(5));
    });
  });

  group('visible groups and preview limits', () {
    test('buildVisibleMentionGroups keeps loading/error/non-empty only', () {
      final groups = [
        MentionResultGroup<int>(id: 'a', title: '', items: const []),
        MentionResultGroup<int>(id: 'b', title: '', items: const [], loading: true),
        MentionResultGroup<int>(id: 'c', title: '', items: const [], errorText: 'x'),
        MentionResultGroup<int>(id: 'd', title: '', items: const [1]),
      ];
      expect(buildVisibleMentionGroups(groups).map((g) => g.id), ['b', 'c', 'd']);
    });
    test('getMentionGroupLimitForQuery', () {
      expect(getMentionGroupLimitForQuery(''), mentionDefaultGroupPreviewLimit);
      expect(getMentionGroupLimitForQuery('', 10), 10);
      expect(getMentionGroupLimitForQuery('q'), isNull);
      expect(hasMentionQuery('  '), isFalse);
      expect(hasMentionQuery(' q'), isTrue);
    });
  });

  group('panel routing', () {
    test('@ opens plugins, files, sessions, whiteboards', () {
      expect(getMentionPanelGroupOrder('@'), [
        MentionPanelGroupId.plugins,
        MentionPanelGroupId.files,
        MentionPanelGroupId.sessions,
        MentionPanelGroupId.whiteboards,
      ]);
    });
    test('# opens sessions only, \$ opens skills only, / nothing here', () {
      expect(getMentionPanelGroupOrder('#'), [MentionPanelGroupId.sessions]);
      expect(getMentionPanelGroupOrder(r'$'), [MentionPanelGroupId.skills]);
      expect(getMentionPanelGroupOrder('/'), isEmpty);
      expect(getMentionPanelGroupOrder(null), isEmpty);
    });
    test('session scope follows the trigger', () {
      expect(getSessionMentionWorkspaceScope('#'),
          SessionMentionWorkspaceScope.sameAuthorityWorkspaces);
      expect(getSessionMentionWorkspaceScope('@'),
          SessionMentionWorkspaceScope.currentWorkspace);
      expect(getSessionMentionWorkspaceScope(r'$'),
          SessionMentionWorkspaceScope.currentWorkspace);
    });
  });

  group('mention markdown', () {
    test('file mention uses basename label and ./ normalized target', () {
      expect(buildFileMentionMarkdown('src/main.dart', 'main.dart'),
          '[main.dart](./src/main.dart)');
      expect(buildFileMentionMarkdown('src/dir', 'dir', 'directory'),
          '[dir](./src/dir/)');
      expect(buildFileMentionMarkdown('/abs/x', 'x'), '[x](/abs/x)');
    });
    test('labels and destinations are escaped', () {
      expect(buildFileMentionMarkdown('a]b', 'a[b'), r'[a\[b](./a]b)');
    });
    test('skill/subagent/session/plugin builders', () {
      expect(buildSkillMentionMarkdown('code-review'), r'$code-review');
      expect(buildSkillMentionMarkdown('code-review', 'skills/cr.md'),
          r'[$code-review](./skills/cr.md)');
      expect(buildSubagentMentionMarkdown('reviewer'), '@reviewer');
      expect(buildSessionMentionMarkdown('sess_1'), '#sess_1');
      expect(buildSessionMentionMarkdown('sess_1', 'Login fix'),
          '[#Login fix](#sess_1)');
      expect(buildPluginMentionMarkdown('Clock', 'clock@official'),
          '[@Clock](plugin://clock@official)');
    });
    test('buildMentionMarkdown routes by category', () {
      expect(
          buildMentionMarkdown(MentionItem(
              id: '1',
              category: MentionCategory.sessions,
              label: 'Login fix',
              description: '',
              value: 'sess_1',
              markdown: '')),
          '[#Login fix](#sess_1)');
    });
    test('parseMentionMarkdown rebuilds typed parts', () {
      final parts = parseMentionMarkdown(
          'see [main.dart](./src/main.dart) and \$skill-x plus @agent-y and #sess_9 end');
      final types = parts.map((p) => p.type).toList();
      expect(types, containsAllInOrder([
        MentionTextPartType.text,
        MentionTextPartType.file,
        MentionTextPartType.text,
        MentionTextPartType.skill,
        MentionTextPartType.text,
        MentionTextPartType.subagent,
        MentionTextPartType.text,
        MentionTextPartType.session,
        MentionTextPartType.text,
      ]));
      expect(parts.firstWhere((p) => p.type == MentionTextPartType.file).label,
          'main.dart');
      expect(parts.firstWhere((p) => p.type == MentionTextPartType.skill).label,
          'skill-x');
    });
    test('directory and plugin links keep their kinds', () {
      final dir = parseMentionMarkdown('[build](./src/build/)').single;
      expect(dir.type, MentionTextPartType.directory);
      final plug =
          parseMentionMarkdown('[@Clock](plugin://clock@official)').single;
      expect(plug.type, MentionTextPartType.plugin);
      expect(plug.pluginId, 'clock@official');
      expect(plug.label, 'Clock');
      // invalid stable id: still a plugin part, no id
      final bad = parseMentionMarkdown('[@X](plugin://nope)').single;
      expect(bad.type, MentionTextPartType.plugin);
      expect(bad.pluginId, isNull);
    });
    test('renderMentionMarkdownAsPlainText strips links and leading @', () {
      expect(renderMentionMarkdownAsPlainText('a [@Clock](plugin://c@d) b'),
          'a Clock b');
      expect(renderMentionMarkdownAsPlainText('[main.dart](./m)'), 'main.dart');
    });
    test('formatSkillMentionDisplayLabel', () {
      expect(formatSkillMentionDisplayLabel('code-review'), 'Code Review');
      expect(formatSkillMentionDisplayLabel('my custom'), 'my custom');
      expect(formatSkillMentionDisplayLabel(''), '');
    });
  });

  group('v4 slash commands', () {
    test('compact / compress parse', () {
      expect(parseV4VisibleSlashCommand('/compact'), isA<V4CompactCommand>());
      expect(
          parseV4VisibleSlashCommand(' /compress '), isA<V4CompactCommand>());
    });
    test('non-slash or unknown command gives null', () {
      expect(parseV4VisibleSlashCommand('hello'), isNull);
      expect(parseV4VisibleSlashCommand('/unknown x'), isNull);
    });
    test('attachments disable slash commands entirely', () {
      expect(parseV4VisibleSlashCommand('/compact', attachmentCount: 1), isNull);
      expect(parseV4VisibleSlashCommand('/compact', contextAttachmentCount: 1),
          isNull);
    });
    test('goal variants', () {
      expect(parseV4VisibleSlashCommand('/goal'), isA<V4EmptyGoalCommand>());
      expect(parseV4VisibleSlashCommand('/goal resume'),
          isA<V4ResumeGoalCommand>());
      for (final a in ['pause', 'clear', 'show']) {
        final c = parseV4VisibleSlashCommand('/goal $a');
        expect(c, isA<V4UnsupportedGoalCommand>());
        expect((c as V4UnsupportedGoalCommand).action, a);
      }
      final send = parseV4VisibleSlashCommand('/goal ship the feature');
      expect(send, isA<V4SendGoalCommand>());
      expect((send as V4SendGoalCommand).objective, 'ship the feature');
      final replace = parseV4VisibleSlashCommand('/target replace new plan');
      expect(replace, isA<V4SendGoalCommand>());
      expect((replace as V4SendGoalCommand).objective, 'new plan');
      expect(parseV4VisibleSlashCommand('/goal replace'),
          isA<V4EmptyGoalCommand>());
    });
    test('side/btw selection commands', () {
      final c = parseSelectionSideSlashCommand('/side check this code');
      expect(c, isNotNull);
      expect(c!.command, 'side');
      expect(c.text, 'check this code');
      expect(parseSelectionSideSlashCommand('/btw'), isNull); // no text
      expect(parseSelectionSideSlashCommand('/side x', attachmentCount: 1),
          isNull);
      // enabledCommandNames gate: same-named CLI command wins
      expect(
          parseSelectionSideSlashCommand('/side x',
              enabledCommandNames: ['goal']), isNull);
      expect(
          parseSelectionSideSlashCommand('/side x',
              enabledCommandNames: ['/side']),
          isNotNull);
    });
    test('queued goal text wrapping and objective extraction', () {
      expect(v4QueuedCommandText('sendText', 'hi'), 'hi');
      expect(v4QueuedCommandText('sendGoalCommand', 'ship it'), '/goal ship it');
      expect(v4QueuedCommandText('sendGoalCommand', '/goal x'), '/goal x');
      expect(extractV4GoalObjective('ship it'), 'ship it');
      expect(extractV4GoalObjective('/target new plan'), 'new plan');
    });
  });

  group('slash suggestion ranking (INFERRED core)', () {
    PromptInputSuggestionItem s(String label, [String? value]) =>
        PromptInputSuggestionItem(id: label, label: label, value: value ?? label);
    test('filter keeps order on empty query, ranks on query', () {
      final items = [s('beta'), s('alpha'), s('alps')];
      expect(filterPromptInputSuggestions(items, null).map((i) => i.label),
          ['beta', 'alpha', 'alps']);
      // prefix matches rank by remaining length: alps(2) beats alpha(3)
      expect(filterPromptInputSuggestions(items, 'al').map((i) => i.label),
          ['alps', 'alpha']);
      expect(filterPromptInputSuggestions(items, 'zzz'), isEmpty);
    });
    test('best index: 0 with no query, best label/value match otherwise', () {
      final items = [s('compact'), s('goal'), s('review', 'rev')];
      expect(getBestPromptInputSuggestionIndex(items, null), 0);
      expect(getBestPromptInputSuggestionIndex(items, 'rev'), 2);
      expect(getBestPromptInputSuggestionIndex(items, 'zzz'), 0);
      expect(getBestPromptInputSuggestionIndex(const [], 'x'), 0);
    });
  });
}
