import 'identity.dart';
import 'model.dart';

enum GroupKind { execute, explore, changes, cua }

sealed class RowOrGroup {}

class SingleRow extends RowOrGroup {
  final ToolCallRow row;
  SingleRow(this.row);
}

class RowGroup extends RowOrGroup {
  final GroupKind kind;
  final List<ToolCallRow> rows;
  final bool inProgress;
  RowGroup(this.kind, this.rows, this.inProgress);

  /// Anchor key: first real row so expansion state survives re-parenting.
  String get key => '${kind.name}:${rows.first.toolCallId}';
}

class GroupSettings {
  final bool explore, execute, changes;
  const GroupSettings(
      {this.explore = true, this.execute = true, this.changes = false});
}

const _readOnlyShell = [
  'ls',
  'cat',
  'head',
  'tail',
  'pwd',
  'find',
  'grep',
  'rg',
  'wc',
  'tree',
  'stat'
];

GroupKind? _kindOf(ToolCallRow r) {
  final f = familyOf(r.toolName);
  switch (f) {
    case ToolFamily.fileRead:
    case ToolFamily.search:
      return GroupKind.explore;
    case ToolFamily.shell:
      final cmd = '${r.inputMap['command'] ?? ''}'.trim();
      // original collectCommandStrings: split on && || ; and classify every part
      final parts = cmd
          .split(RegExp(r'&&|\|\||;'))
          .map((e) => e.trim())
          .where((e) => e.isNotEmpty)
          .toList();
      final ok = parts.isNotEmpty &&
          parts.every((p) =>
              !RegExp(r'[&|><`$]').hasMatch(p) &&
              _readOnlyShell.contains(p.split(RegExp(r'\s+')).first));
      return ok ? GroupKind.explore : GroupKind.execute;
    case ToolFamily.fileWrite:
      return GroupKind.changes;
    case ToolFamily.cua:
      return GroupKind.cua;
    default:
      return null;
  }
}

bool _enabled(GroupKind k, GroupSettings s) => switch (k) {
      GroupKind.explore => s.explore,
      GroupKind.execute => s.execute,
      GroupKind.changes => s.changes,
      GroupKind.cua => true,
    };

/// A parent exists only for 2+ consecutive compatible rows. In progress while it
/// is the visible tail of a running segment; completed once any non-member follows.
/// Child status never sets parent status.
List<RowOrGroup> groupRows(List<ToolCallRow> rows,
    {GroupSettings settings = const GroupSettings(),
    bool segmentRunning = false}) {
  final out = <RowOrGroup>[];
  var i = 0;
  while (i < rows.length) {
    final k = _kindOf(rows[i]);
    if (k == null || !_enabled(k, settings)) {
      out.add(SingleRow(rows[i]));
      i++;
      continue;
    }
    var j = i + 1;
    while (j < rows.length && _kindOf(rows[j]) == k) {
      j++;
    }
    final run = rows.sublist(i, j);
    // Computer Use groups even a single call (conversationCuaGroups.ts).
    if (run.length >= 2 || k == GroupKind.cua) {
      out.add(RowGroup(k, run, segmentRunning && j == rows.length));
    } else {
      out.add(SingleRow(run.first));
    }
    i = j;
  }
  return out;
}
