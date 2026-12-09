import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart' show Provider;
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import 'port.dart';

/// Composer controller that can be told to re-run suggestions when an async
/// source finishes (ReevComposer re-evaluates on controller notifications).
class FlowComposerController extends ReevComposerController {
  FlowComposerController({super.text});
  bool _disposed = false;
  void refresh() {
    if (!_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

class SlashCommand {
  const SlashCommand(this.name, this.description, {this.inputHint, this.isSkill = false, this.isAgent = false, this.path});
  final String name, description;
  final String? inputHint;

  /// Skill file path: gives the skill mention its stable link destination.
  final String? path;
  final bool isSkill, isAgent;

  static SlashCommand? fromMap(Map<String, dynamic> m) {
    final n = m['name'];
    if (n is! String || n.isEmpty) return null;
    return SlashCommand(n, (m['description'] as String?) ?? '',
        inputHint: m['inputHint'] as String?, isSkill: m['kind'] == 'skill', isAgent: m['kind'] == 'subagent', path: m['path'] as String?);
  }
}

int? _fuzzy(String text, String query) {
  final t = text.toLowerCase();
  final q = query.trim().toLowerCase();
  if (q.isEmpty) return 0;
  if (t.startsWith(q)) return t.length - q.length;
  final i = t.indexOf(q);
  if (i != -1) return 100 + i;
  var score = 200, start = 0;
  for (final ch in q.split('')) {
    final f = t.indexOf(ch, start);
    if (f == -1) return null;
    score += f - start;
    start = f + 1;
  }
  return score + (t.length - q.length);
}

/// Port of `filterSlashCommands` (slashCommands.ts): name score, description
/// +300, hint +500; ties by name length then name.
List<SlashCommand> filterSlashCommands(List<SlashCommand> all, String query) {
  final q = query.trim().toLowerCase();
  if (q.isEmpty) return all;
  final scored = <(SlashCommand, int)>[];
  for (final c in all) {
    final n = _fuzzy(c.name, q);
    final d = _fuzzy(c.description, q);
    final h = _fuzzy(c.inputHint ?? '', q);
    final best = [?n, if (d != null) d + 300, if (h != null) h + 500];
    if (best.isEmpty) continue;
    best.sort();
    scored.add((c, best.first));
  }
  scored.sort((a, b) {
    if (a.$2 != b.$2) return a.$2.compareTo(b.$2);
    if (a.$1.name.length != b.$1.name.length) return a.$1.name.length.compareTo(b.$1.name.length);
    return a.$1.name.compareTo(b.$1.name);
  });
  return [for (final s in scored) s.$1];
}

/// A plugin / session / subagent candidate for `@` (and `/` for agents).
class MentionEntry {
  const MentionEntry(this.id, this.label, {this.description = '', this.disabledReason});
  final String id, label, description;

  /// Non-null = visible but not selectable (plugin name conflict).
  final String? disabledReason;
}

/// App-provided candidates the wire config does not carry.
class MentionCatalog {
  const MentionCatalog({this.plugins = const [], this.sessions = const [], this.subagents = const [], this.boards = const []});
  final List<MentionEntry> plugins, sessions, subagents, boards;
}

final mentionCatalogProvider = Provider<MentionCatalog>((_) => const MentionCatalog());

/// Section titles (localized by the app: Commands, Agents, Skills, Plugins,
/// Files, Sessions).
class SuggestionTitles {
  const SuggestionTitles(
      {required this.commands,
      required this.agents,
      required this.skills,
      required this.plugins,
      required this.files,
      required this.sessions,
      this.boards = 'Boards'});
  final String commands, agents, skills, plugins, files, sessions, boards;
}

List<MentionEntry> _filterEntries(List<MentionEntry> all, String query, {bool describe = true}) {
  final q = query.trim();
  if (q.isEmpty) return all;
  final scored = <(MentionEntry, int)>[];
  for (final e in all) {
    final l = _fuzzy(e.label, q);
    final d = describe ? _fuzzy(e.description, q) : null;
    final best = [?l, if (d != null) d + 100];
    if (best.isEmpty) continue;
    best.sort();
    scored.add((e, best.first));
  }
  scored.sort((a, b) => a.$2.compareTo(b.$2));
  return [for (final s in scored) s.$1];
}

/// Synchronous `suggestionsFor` for ReevComposer, routed like the original
/// (mentionPanelRouting.ts plus SlashCommandPlugin.tsx for the `/` panel).
class ComposerSuggestionSource {
  ComposerSuggestionSource({
    required this.workspacePath,
    required this.port,
    required this.commands,
    required this.onChanged,
    required this.titles,
    this.catalog = _emptyCatalog,
    this.limit = 8,
    this.debounce = const Duration(milliseconds: 120),
  });

  static MentionCatalog _emptyCatalog() => const MentionCatalog();

  final String workspacePath;
  final ComposerPort port;
  final List<SlashCommand> Function() commands;
  final MentionCatalog Function() catalog;
  final SuggestionTitles titles;
  final void Function() onChanged;
  final int limit;
  final Duration debounce;

  final Map<String, List<FileHit>> _cache = {};
  String _latest = '';
  Timer? _timer;
  int _gen = 0;

  Iterable<ReevSuggestion> _entries(List<MentionEntry> items, ReevChipKind kind, String group, int max) => [
        for (final e in items.take(max))
          ReevSuggestion(
            chip: ReevComposerChip(kind: kind, label: e.label, id: e.id),
            subtitle: e.disabledReason ?? (e.description.isEmpty ? null : e.description),
            group: group,
            enabled: e.disabledReason == null,
          ),
      ];

  List<ReevSuggestion> _slashEntries(
    List<SlashCommand> all,
    String query,
    int max, {
    required ReevChipKind kind,
    required String group,
  }) =>
      [
        for (final c in filterSlashCommands(all, query).take(max))
          ReevSuggestion(
            chip: ReevComposerChip(kind: kind, label: c.name, id: c.path ?? c.name),
            subtitle: c.description.isEmpty ? null : c.description,
            group: group,
          ),
      ];

  /// One panel per trigger, groups in a fixed order:
  ///  `/` (line start only): commands, then skills, then subagents - the
  ///     reference's single panel (SlashCommandPlugin.tsx:223-230 @82a618d4), so typing
  ///     `/` finds a skill, which the split `$`-only panel never did.
  ///  `$`: skills only (kept: the phone keyboard makes a line-start `/`
  ///     awkward, and the hint row advertises the trigger).
  ///  `@`: plugins, files, sessions (async file search, stale-guarded).
  /// With no query every command and every skill is listed, as the reference's
  /// panel does; the `@` groups preview 3 plugins/sessions, 3 subagents and 10
  /// files. With a query each group is capped at [limit].
  List<ReevSuggestion> suggestionsFor(String trigger, String query) {
    final has = query.trim().isNotEmpty;
    final preview = has ? limit : 3;
    final perGroup = has ? limit : 1000;
    if (trigger == '/' || trigger == r'$') {
      final all = commands();
      final skills = [for (final c in all) if (c.isSkill) c];
      if (trigger == r'$') {
        return _slashEntries(skills, query, perGroup,
            kind: ReevChipKind.skill, group: titles.skills);
      }
      return [
        ..._slashEntries(
          [for (final c in all) if (!c.isSkill && !c.isAgent) c],
          query,
          perGroup,
          kind: ReevChipKind.command,
          group: titles.commands,
        ),
        ..._slashEntries(skills, query, perGroup,
            kind: ReevChipKind.skill, group: titles.skills),
        ..._entries(_filterEntries(catalog().subagents, query),
            ReevChipKind.subagent, titles.agents, preview),
      ];
    }
    if (trigger == '#') {
      // The reference routes `#` to sessions alone and never falls back to the
      // mixed list (MentionPlugin.tsx:176-177, mentionPanelRouting.ts:25-42
      // @82a618d4). Widening the search to same-authority workspaces is not
      // wired here yet: the session index we hold is the current one.
      return _entries(_filterEntries(catalog().sessions, query),
              ReevChipKind.session, titles.sessions, perGroup)
          .toList();
    }
    _latest = query;
    final hit = _cache[query];
    if (hit == null) _schedule(query);
    // While the answer is pending, show the nearest earlier prefix result.
    final shown = hit ?? _cache[_nearest(query)] ?? const <FileHit>[];
    final c = catalog();
    return [
      ..._entries(_filterEntries(c.plugins, query, describe: false), ReevChipKind.plugin, titles.plugins, preview),
      for (final f in shown.take(has ? limit : 10))
        ReevSuggestion(
          chip: ReevComposerChip(kind: ReevChipKind.file, label: f.name, id: f.isDirectory ? '${f.path}/' : f.path),
          subtitle: f.path,
          group: titles.files,
        ),
      ..._entries(_filterEntries(c.sessions, query), ReevChipKind.session, titles.sessions, preview),
      ..._entries(_filterEntries(c.boards, query), ReevChipKind.session, titles.boards, preview),
    ];
  }

  String _nearest(String q) {
    for (var i = q.length - 1; i >= 0; i--) {
      if (_cache.containsKey(q.substring(0, i))) return q.substring(0, i);
    }
    return '';
  }

  void _schedule(String query) {
    _timer?.cancel();
    final gen = ++_gen;
    _timer = Timer(debounce, () async {
      try {
        final r = await port.searchFiles(workspacePath, query);
        _cache[query] = r;
        if (gen == _gen && _latest == query) onChanged();
      } catch (_) {
        // Search failure shows nothing; typing again retries.
      }
    });
  }

  void dispose() => _timer?.cancel();
}

List<SlashCommand> slashCommandsFrom(WorkspaceConfig c) =>
    [for (final m in c.slashCommands) ?SlashCommand.fromMap(m)];

String _esc(String s) => s.replaceAll(r'\', r'\\').replaceAll('[', r'\[').replaceAll(']', r'\]');
String _dest(String d) {
  final e = d.replaceAll(r'\', r'\\').replaceAll('>', r'\>');
  final ok = d.startsWith('/') || d.startsWith('./') || d.startsWith('../') || d.startsWith('#') ||
      RegExp(r'^[a-zA-Z][a-zA-Z\d+.-]*:').hasMatch(d);
  return ok ? e : './$e';
}

/// Canonical prompt text for the wire (port of mentionMarkdown.ts): the wire
/// has no mention field, so chips must be inside the text.
///  file/dir  -> `[name](./relative/path)` (dirs end with `/`)
///  skill     -> `[$name](path)` or `$name` without a path
///  command   -> `/name`
///  subagent  -> `@name`, session -> `#id`, plugin -> `[@Label](plugin://id)`
String serializeComposerMarkdown(ReevComposerController c) {
  final chips = c.chips;
  var i = 0;
  final b = StringBuffer();
  for (final r in c.text.runes) {
    if (r < 0xE000 || r > 0xF8FF || i >= chips.length) {
      b.writeCharCode(r);
      continue;
    }
    final chip = chips[i++];
    final id = chip.id;
    b.write(switch (chip.kind) {
      ReevChipKind.file => '[${_esc(chip.label)}](${_dest(id ?? chip.label)})',
      ReevChipKind.skill =>
        (id == null || id == chip.label) ? '\$${chip.label}' : '[${_esc('\$${chip.label}')}](${_dest(id)})',
      ReevChipKind.command => '/${chip.label}',
      ReevChipKind.subagent => '@${chip.label}',
      ReevChipKind.session => (id == null || id == chip.label)
          ? '#${chip.label}'
          : '[${_esc('#${chip.label}')}](#${id.replaceAll('>', r'\>')})',
      ReevChipKind.plugin => '[${_esc('@${chip.label}')}](plugin://${id ?? chip.label})',
    });
  }
  return b.toString();
}
