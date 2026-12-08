import 'dart:async';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'fakes.dart';

const titles = SuggestionTitles(commands: 'Commands', agents: 'Agents', skills: 'Skills', plugins: 'Plugins', files: 'Files', sessions: 'Sessions');

void main() {
  const cmds = [
    SlashCommand('compact', 'Compact the conversation'),
    SlashCommand('review', 'Review changes', inputHint: 'path'),
    SlashCommand('init', 'Create AGENTS.md'),
    SlashCommand('pdf', 'PDF skill', isSkill: true),
  ];

  test('slash filter: prefix beats substring beats description; ties by length', () {
    expect(filterSlashCommands(cmds, '').length, 4);
    expect(filterSlashCommands(cmds, 'co').first.name, 'compact');
    expect(filterSlashCommands(cmds, 'view').first.name, 'review');
    expect(filterSlashCommands(cmds, 'agents').map((c) => c.name), ['init']); // via description
    expect(filterSlashCommands(cmds, 'zzz'), isEmpty);
    expect(filterSlashCommands(cmds, 'cmpt').first.name, 'compact'); // subsequence
  });

  test('slash source: `/` is one panel - commands, then skills, then agents', () {
    final s = ComposerSuggestionSource(
        workspacePath: '/w',
        port: FakePort(),
        commands: () => cmds,
        onChanged: () {},
        titles: titles,
        catalog: () => const MentionCatalog(subagents: [MentionEntry('ag-1', 'reviewer')]));
    final r = s.suggestionsFor(r'$', 'p');
    expect(r.first.chip.kind, ReevChipKind.skill);
    // `/` reaches skills: the reference has one panel with three groups, so a
    // user who types `/` finds a skill (the split `$` panel was ours alone).
    final slash = s.suggestionsFor('/', '');
    // The exact sequence, not the set of groups: interleaved groups would pass
    // a set comparison and still be the bug this test exists for.
    expect(slash.map((e) => e.chip.kind).toList(), [
      ReevChipKind.command,
      ReevChipKind.command,
      ReevChipKind.command,
      ReevChipKind.skill,
      ReevChipKind.subagent,
    ]);
    expect(slash.map((e) => e.group).toSet().toList(), ['Commands', 'Skills', 'Agents']);
    expect(slash.where((e) => e.chip.kind == ReevChipKind.skill).map((e) => e.chip.label), ['pdf']);
    expect(s.suggestionsFor('/', 'com').first.chip.kind, ReevChipKind.command);
    s.dispose();
  });

  test('@ group order is plugins, files, sessions; no query previews 3 per group', () {
    final s = ComposerSuggestionSource(
        workspacePath: '/w',
        port: FakePort(),
        commands: () => const [],
        onChanged: () {},
        titles: titles,
        catalog: () => MentionCatalog(
            plugins: [for (var i = 0; i < 5; i++) MentionEntry('p$i', 'plug$i')],
            sessions: [for (var i = 0; i < 5; i++) MentionEntry('s$i', 'sess$i')]));
    final r = s.suggestionsFor('@', '');
    expect(r.map((e) => e.group).toSet().toList(), ['Plugins', 'Sessions']);
    expect(r.where((e) => e.group == 'Plugins').length, 3);
    expect(s.suggestionsFor('@', 'plug').where((e) => e.group == 'Plugins').length, 5);
    s.dispose();
  });

  test('workspace config slash maps parse and skip invalid entries', () {
    final cfg = const WorkspaceConfig().copyWith(slashCommands: [
      {'name': 'a', 'description': 'd'},
      {'description': 'no name'},
      {'name': 's', 'kind': 'skill'},
    ]);
    final l = slashCommandsFrom(cfg);
    expect(l.map((c) => c.name), ['a', 's']);
    expect(l.last.isSkill, isTrue);
  });

  test('@ file search: async, cached, stale answer for an old query is dropped', () async {
    final port = FakePort();
    port.searchGates['ma'] = Completer<List<FileHit>>();
    var changed = 0;
    final s = ComposerSuggestionSource(
        workspacePath: '/w',
        port: port,
        commands: () => const [],
        onChanged: () => changed++,
        titles: titles,
        debounce: Duration.zero);
    expect(s.suggestionsFor('@', 'ma'), isEmpty); // pending
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(port.searches, ['ma']);
    port.files = const [FileHit('/w/src/main.dart')];
    expect(s.suggestionsFor('@', 'mai'), isEmpty); // newer query supersedes 'ma'
    port.searchGates['ma']!.complete([const FileHit('/w/old.dart')]);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(changed, 1); // only the 'mai' answer notified
    final r = s.suggestionsFor('@', 'mai');
    expect(r.single.chip.kind, ReevChipKind.file);
    expect(r.single.chip.label, 'main.dart');
    expect(r.single.subtitle, '/w/src/main.dart');
    // cached: no second search
    s.suggestionsFor('@', 'mai');
    expect(port.searches.where((q) => q == 'mai').length, 1);
    s.dispose();
  });

  test('catalog: fallback to first provider/model, restore never invents a level', () {
    const c = ModelCatalog([ProviderOption('a', 'A')], [
      ModelOption('a', 'm1', 'M1', thoughtLevels: ['Off', 'Low', 'High']),
      ModelOption('a', 'm2', 'M2'),
    ]);
    var s = resolveSelection(c, null)!;
    expect((s.modelId, s.thoughtIndex), ('m1', 2)); // fresh composer: highest
    // A saved selection with no usable level keeps the model and clears the
    // level (reference: normalizeModelSelection drops it, never fills one in).
    s = resolveSelection(c, {'providerId': 'zzz', 'modelId': 'nope', 'thought': 9})!;
    expect((s.providerId, s.modelId, s.thoughtIndex), ('a', 'm1', null));
    s = resolveSelection(c, {'providerId': 'a', 'modelId': 'm1', 'thought': 3})!;
    expect(s.thoughtIndex, isNull);
    s = resolveSelection(c, {'providerId': 'a', 'modelId': 'm2', 'thought': 3})!;
    expect((s.modelId, s.thoughtIndex), ('m2', null));
    expect(resolveSelection(const ModelCatalog([], []), null), isNull);
  });

  test('`#` is the session trigger: sessions alone, never the mixed list', () {
    final s = ComposerSuggestionSource(
        workspacePath: '/w',
        port: FakePort(),
        commands: () => cmds,
        onChanged: () {},
        titles: titles,
        catalog: () => const MentionCatalog(
              plugins: [MentionEntry('pl-1', 'plugin-one')],
              sessions: [
                MentionEntry('s-1', 'first chat'),
                MentionEntry('s-2', 'second chat'),
              ],
            ));
    // Row 42: the reference routes `#` to sessions and nothing else
    // (MentionPlugin.tsx:176-177, mentionPanelRouting.ts:25-42 @82a618d4). It
    // must not fall back to the mixed @ list.
    final hash = s.suggestionsFor('#', '');
    expect(hash.map((e) => e.chip.kind).toSet().toList(), [ReevChipKind.session]);
    expect(hash.map((e) => e.chip.label).toList(), ['first chat', 'second chat']);
    expect(s.suggestionsFor('#', 'second').single.chip.label, 'second chat');

    // The three triggers that were already there are untouched - the scanner
    // and this source are shared, so this is the assertion that matters most.
    final at = s.suggestionsFor('@', '');
    expect(at.map((e) => e.chip.kind).toSet(),
        {ReevChipKind.plugin, ReevChipKind.session});
    expect(s.suggestionsFor('/', '').first.chip.kind, ReevChipKind.command);
    expect(s.suggestionsFor(r'$', '').first.chip.kind, ReevChipKind.skill);
    s.dispose();
  });
}
