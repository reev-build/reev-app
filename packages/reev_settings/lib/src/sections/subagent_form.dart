import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';
import 'forms.dart';

/// Tool names the reference offers for a custom tool list
/// (SubagentsSection.tsx TOOL_OPTIONS).
const subagentToolOptions = [
  'Read',
  'Grep',
  'Glob',
  'Bash',
  'Edit',
  'Write',
  'WebFetch',
  'WebSearch',
  'TodoWrite',
];

const subagentColors = [
  'blue',
  'cyan',
  'green',
  'yellow',
  'orange',
  'red',
  'pink',
  'purple',
];

Color subagentColor(String? name) => switch (name) {
  'blue' => const Color(0xFF3B82F6),
  'cyan' => const Color(0xFF06B6D4),
  'green' => const Color(0xFF22C55E),
  'yellow' => const Color(0xFFEAB308),
  'orange' => const Color(0xFFF97316),
  'red' => const Color(0xFFEF4444),
  'pink' => const Color(0xFFEC4899),
  'purple' => const Color(0xFFA855F7),
  _ => const Color(0xFF9CA3AF),
};

String _colorLabel(SectionScope s, String c) => switch (c) {
  'blue' => s.l.settingsSubagentsColorBlue,
  'cyan' => s.l.settingsSubagentsColorCyan,
  'green' => s.l.settingsSubagentsColorGreen,
  'yellow' => s.l.settingsSubagentsColorYellow,
  'orange' => s.l.settingsSubagentsColorOrange,
  'red' => s.l.settingsSubagentsColorRed,
  'pink' => s.l.settingsSubagentsColorPink,
  _ => s.l.settingsSubagentsColorPurple,
};

/// Create / edit sheet for a subagent definition. Model, permission mode,
/// max turns, skills and background are not edited here yet (the hub keeps
/// them when updating only if they are re-sent, so edits drop them).
class SubagentForm extends StatefulWidget {
  const SubagentForm({
    super.key,
    required this.scope,
    this.initial,
    required this.onSave,
    required this.onClose,
    this.onDelete,
  });
  final SectionScope scope;
  final SubagentItem? initial;

  /// Edit only; returns an error text or null when deleted.
  final Future<String?> Function()? onDelete;

  /// Returns an error text to show, or null when saved.
  final Future<String?> Function(SubagentItem next) onSave;
  final VoidCallback onClose;
  @override
  State<SubagentForm> createState() => _SubagentFormState();
}

class _SubagentFormState extends State<SubagentForm> {
  late final _name = TextEditingController(text: widget.initial?.name ?? '');
  late final _desc = TextEditingController(
    text: widget.initial?.description ?? '',
  );
  late final _prompt = TextEditingController(
    text: widget.initial?.systemPrompt ?? '',
  );
  late String _color = widget.initial?.color ?? 'yellow';
  late bool _inject = widget.initial?.injectAgentsMd ?? true;
  late bool _workspace = widget.initial?.scopeIsWorkspace ?? false;
  late bool _all = () {
    final t = widget.initial?.tools;
    return t == null || t.isEmpty || t.contains('*');
  }();
  late final Set<String> _tools = {
    for (final t in widget.initial?.tools ?? const <String>[])
      if (subagentToolOptions.contains(t)) t,
  };

  /// Tool strings the form has no checkbox for (mcp__x, Agent(...), ...).
  /// Kept and merged back on save so editing never deletes them (reference:
  /// getPreservedTools / mergeTools).
  late final List<String> _preservedTools = [
    for (final t in widget.initial?.tools ?? const <String>[])
      if (t != '*' && t.isNotEmpty && !subagentToolOptions.contains(t)) t,
  ];
  bool _saving = false;
  String? _saveError;

  @override
  void dispose() {
    for (final c in [_name, _desc, _prompt]) {
      c.dispose();
    }
    super.dispose();
  }

  String? get _nameError {
    if (_name.text.isEmpty) return null;
    final n = _name.text.trim();
    final l = widget.scope.l;
    if (n.length < 3 || n.length > 50) {
      return l.settingsSubagentsFormValidationNameLength('50', '3');
    }
    if (!RegExp(r'^[A-Za-z0-9-]+$').hasMatch(n)) {
      return l.settingsSubagentsFormValidationNameCharacters;
    }
    return null;
  }

  bool get _valid =>
      RegExp(r'^[A-Za-z0-9-]{3,50}$').hasMatch(_name.text.trim()) &&
      _desc.text.trim().isNotEmpty &&
      _prompt.text.trim().isNotEmpty;

  String? _errText(String? err) {
    if (err == null) return null;
    final l = widget.scope.l;
    return err.contains('conflict')
        ? l.settingsSubagentsSaveConflict
        : l.settingsSubagentsSaveFailed;
  }

  Future<void> _save() async {
    setState(() {
      _saving = true;
      _saveError = null;
    });
    final merged = _all
        ? <String>[]
        : <String>{
            ...subagentToolOptions.where(_tools.contains),
            ..._preservedTools,
          }.toList();
    final List<String>? tools = merged.isEmpty ? null : merged;
    final next = SubagentItem(
      name: _name.text.trim(),
      description: _desc.text.trim(),
      color: _color,
      systemPrompt: _prompt.text.trim(),
      tools: tools,
      toolsCount: tools?.length,
      injectAgentsMd: _inject,
      scopeIsWorkspace: _workspace,
      enabled: widget.initial?.enabled ?? true,
      id: widget.initial?.id,
      path: widget.initial?.path,
      extra: widget.initial?.extra ?? const {},
    );
    final err = await widget.onSave(next);
    if (!mounted) return;
    setState(() {
      _saving = false;
      _saveError = _errText(err);
    });
  }

  Future<void> _delete() async {
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsSubagentsDeleteTitle),
        content: Text(l.settingsSubagentsDeleteDescription(_name.text.trim())),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(l.commonCancel),
          ),
          TextButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(l.commonDelete),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;
    setState(() => _saving = true);
    final err = await widget.onDelete!();
    if (!mounted) return;
    setState(() {
      _saving = false;
      _saveError = _errText(err);
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final col = context.colors;
    final t = context.typography;
    final editing = widget.initial != null;
    return ListenableBuilder(
      listenable: Listenable.merge([_name, _desc, _prompt]),
      builder: (context, _) => SettingsFormPage(
        scope: widget.scope,
        title: editing ? l.settingsSubagentsEdit : l.settingsSubagentsAddNew,
        description: editing
            ? l.settingsSubagentsEditDescription
            : l.settingsSubagentsAddDescription,
        canSave: _valid && !_saving,
        onClose: widget.onClose,
        onSave: _save,
        children: [
          if (_saveError != null)
            Text(_saveError!, style: t.sm.copyWith(color: col.destructive)),
          settingsScopeField(
            widget.scope,
            _workspace,
            editing ? null : (w) => setState(() => _workspace = w),
          ),
          SettingsFormField(
            label: l.settingsSubagentsFormNameLabel,
            controller: _name,
            hint: l.settingsSubagentsFormNamePlaceholder,
            mono: true,
            error: _nameError,
          ),
          SettingsFormLabeled(
            label: l.settingsSubagentsFormColorLabel,
            child: Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                for (final c in subagentColors)
                  Semantics(
                    button: true,
                    selected: _color == c,
                    label: _colorLabel(widget.scope, c),
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () => setState(() => _color = c),
                      child: SizedBox(
                        width: 48,
                        height: 48,
                        child: Center(
                          child: Container(
                            width: 28,
                            height: 28,
                            decoration: BoxDecoration(
                              color: subagentColor(c),
                              shape: BoxShape.circle,
                              border: Border.all(
                                color: _color == c
                                    ? col.foreground
                                    : Colors.transparent,
                                width: 2,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          SettingsFormField(
            label: l.settingsSubagentsFormDescriptionLabel,
            controller: _desc,
            hint: l.settingsSubagentsFormDescriptionPlaceholder,
          ),
          SettingsFormLabeled(
            label: l.settingsSubagentsFormToolsLabel,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: SettingsSegmentedTabs<bool>(
                    items: [
                      (value: true, label: l.settingsSubagentsFormToolsModeAll),
                      (
                        value: false,
                        label: l.settingsSubagentsFormToolsModeCustom,
                      ),
                    ],
                    value: _all,
                    onChanged: (v) => setState(() {
                      _all = v;
                      if (!v && _tools.isEmpty) _tools.addAll(subagentToolOptions);
                    }),
                  ),
                ),
                const SizedBox(height: 6),
                Text(
                  l.settingsSubagentsFormToolsCardTitle,
                  style: t.sm.copyWith(color: col.foregroundSubtle),
                ),
                if (!_all)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: col.card,
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(color: col.border),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.all(4),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            for (final tool in subagentToolOptions)
                              _ToolCheckbox(
                                key: ValueKey('subagent.tool.$tool'),
                                label: tool,
                                checked: _tools.contains(tool),
                                risky: _riskyTools.contains(tool),
                                onToggle: () => setState(
                                  () => _tools.contains(tool)
                                      ? _tools.remove(tool)
                                      : _tools.add(tool),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
          SettingsFormField(
            label: l.settingsSubagentsFormSystemPromptLabel,
            controller: _prompt,
            hint: l.settingsSubagentsFormSystemPromptPlaceholder,
            lines: 8,
          ),
          SettingsRow(
            label: l.settingsSubagentsFormInjectAgentsMdLabel,
            control: SettingsSwitch(
              value: _inject,
              label: l.settingsSubagentsFormInjectAgentsMdLabel,
              onChanged: (v) => setState(() => _inject = v),
            ),
          ),
          if (editing && widget.onDelete != null)
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: SettingsPillButton(
                label: l.commonDelete,
                onPressed: _saving ? null : _delete,
              ),
            ),
        ],
      ),
    );
  }
}

/// Tools whose chip carries a red risk dot (reference RISKY_TOOLS).
const _riskyTools = {'Bash', 'Edit', 'Write'};

/// Checkbox row (reference ToolCheckbox): 16px box, label, red dot for risky
/// tools. 48dp hit area.
class _ToolCheckbox extends StatelessWidget {
  const _ToolCheckbox({
    super.key,
    required this.label,
    required this.checked,
    required this.risky,
    required this.onToggle,
  });
  final String label;
  final bool checked, risky;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      checked: checked,
      label: label,
      excludeSemantics: true,
      onTap: onToggle,
      child: InkWell(
        borderRadius: BorderRadius.circular(6),
        onTap: onToggle,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Padding(
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 8),
            child: Row(
              children: [
                SizedBox(
                  width: 24,
                  height: 24,
                  child: Center(
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: checked ? c.primary : c.input,
                        borderRadius: BorderRadius.circular(4),
                        border: Border.all(
                          color: checked ? c.primary : c.inputBorder,
                        ),
                      ),
                      child: SizedBox(
                        width: 16,
                        height: 16,
                        child: checked
                            ? Icon(Icons.check, size: 14, color: c.primaryForeground)
                            : null,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    textDirection: TextDirection.ltr,
                    style: t.base.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
                if (risky)
                  DecoratedBox(
                    key: ValueKey('subagent.risk.$label'),
                    decoration: BoxDecoration(
                      color: c.destructive,
                      shape: BoxShape.circle,
                    ),
                    child: const SizedBox(width: 6, height: 6),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
