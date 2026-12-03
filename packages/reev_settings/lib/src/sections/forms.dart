import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../widgets/parts.dart';
import 'common.dart';

/// Form sub-page frame shared by the MCP / command / hook forms.
/// Title row with a back pill, a stack of labelled fields, Cancel + Save at the end.
class SettingsFormPage extends StatelessWidget {
  const SettingsFormPage({
    super.key,
    required this.scope,
    required this.title,
    this.description,
    required this.children,
    required this.canSave,
    required this.onSave,
    required this.onClose,
    this.backLabel,
    this.onDelete,
  });
  final SectionScope scope;
  final String title;
  final String? description;
  final List<Widget> children;
  final bool canSave;
  final VoidCallback onSave, onClose;
  final String? backLabel;

  /// Reference form footer: delete sits on the start side, away from
  /// Cancel/Save (McpServerForm delete, common.delete).
  final VoidCallback? onDelete;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final l = scope.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: Semantics(
                header: true,
                child: Text(
                  title,
                  style: t.lg.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ),
          ],
        ),
        if (description != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: 4),
            child: Text(
              description!,
              style: t.sm.copyWith(color: c.foregroundSubtle, height: 1.4),
            ),
          ),
        const SizedBox(height: 12),
        for (final w in children)
          Padding(padding: const EdgeInsets.only(bottom: 14), child: w),
        const SizedBox(height: 4),
        Row(
          children: [
            if (onDelete != null)
              SettingsPillButton(
                label: l.commonDelete,
                destructive: true,
                onPressed: onDelete,
              ),
            const Spacer(),
            Expanded(
              flex: 3,
              child: Wrap(
                alignment: WrapAlignment.end,
                spacing: 8,
                runSpacing: 8,
                children: [
                  SettingsPillButton(label: l.commonCancel, onPressed: onClose),
                  SettingsPillButton(
                    label: l.commonSave,
                    primary: true,
                    onPressed: canSave ? onSave : null,
                  ),
                ],
              ),
            ),
          ],
        ),
      ],
    );
  }
}

/// Label + rounded input. `lines > 1` makes a multi-line area (smaller radius).
class SettingsFormField extends StatelessWidget {
  const SettingsFormField({
    super.key,
    required this.label,
    required this.controller,
    this.hint,
    this.helper,
    this.error,
    this.mono = false,
    this.lines = 1,
    this.keyboardType,
  });
  final String label;
  final TextEditingController controller;
  final String? hint, helper, error;
  final bool mono;
  final int lines;
  final TextInputType? keyboardType;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final style = (mono ? t.monoBase : t.base).copyWith(color: c.foreground);
    final r = BorderRadius.circular(lines > 1 ? 20 : 22);
    OutlineInputBorder b(Color col, [double w = 1]) => OutlineInputBorder(
      borderRadius: r,
      borderSide: BorderSide(color: col, width: w),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 14, bottom: 4),
          child: Text(
            label,
            style: t.sm.copyWith(
              color: c.foregroundSubtle,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
        Directionality(
          textDirection: mono ? TextDirection.ltr : Directionality.of(context),
          child: TextField(
            controller: controller,
            minLines: lines,
            maxLines: lines,
            keyboardType: keyboardType,
            style: style,
            decoration: InputDecoration(
              isDense: true,
              filled: true,
              fillColor: c.input,
              hintText: hint,
              hintStyle: style.copyWith(color: c.foregroundSubtlest),
              contentPadding: EdgeInsetsDirectional.symmetric(
                horizontal: 16,
                vertical: lines > 1 ? 12 : 13,
              ),
              enabledBorder: b(error != null ? c.destructive : c.inputBorder),
              focusedBorder: b(
                error != null ? c.destructive : c.inputBorderFocused,
                2,
              ),
              border: b(c.inputBorder),
            ),
          ),
        ),
        if (error != null || helper != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(start: 14, top: 4),
            child: Text(
              error ?? helper!,
              style: t.sm.copyWith(
                color: error != null ? c.destructive : c.foregroundSubtle,
              ),
            ),
          ),
      ],
    );
  }
}

class SettingsFormLabeled extends StatelessWidget {
  const SettingsFormLabeled({
    super.key,
    required this.label,
    required this.child,
  });
  final String label;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 14, bottom: 4),
          child: Text(
            label,
            style: context.typography.sm.copyWith(
              color: c.foregroundSubtle,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
        child,
      ],
    );
  }
}

/// Scope picker (user / workspace), locked when editing.
Widget settingsScopeField(
  SectionScope scope,
  bool workspace,
  ValueChanged<bool>? onChanged,
) {
  final l = scope.l;
  return Builder(
    builder: (context) => SettingsFormLabeled(
      label: l.settingsScopeLabel,
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: SettingsSegmentedTabs<bool>(
          items: [
            (value: false, label: l.settingsScopeUser),
            (value: true, label: l.settingsScopeWorkspace),
          ],
          value: workspace,
          onChanged: onChanged ?? (_) {},
        ),
      ),
    ),
  );
}

// ---------------------------------------------------------------- MCP

class McpFormValue {
  McpFormValue({
    this.name = '',
    this.type = 'stdio',
    this.command = '',
    this.args = '',
    this.url = '',
    this.timeoutMs = '',
    this.protocol = '',
    this.env = '',
    this.workspace = false,
  });
  String name, type, command, args, url, timeoutMs, protocol, env;
  bool workspace;
}

/// Form value -> mcp-sync server config object (overlay 84 contract: stdio
/// {command, args?, env?} or remote {type, url, headers?}).
Map<String, Object?> mcpFormConfig(McpFormValue v) {
  Map<String, Object?>? env() {
    final out = <String, Object?>{};
    for (final line in v.env.split('\n')) {
      final i = line.indexOf('=');
      if (i > 0) out[line.substring(0, i).trim()] = line.substring(i + 1).trim();
    }
    return out.isEmpty ? null : out;
  }

  if (v.type == 'stdio') {
    return {
      'command': v.command.trim(),
      if (v.args.trim().isNotEmpty) 'args': v.args.trim().split(RegExp(r'\s+')),
      if (env() != null) 'env': env(),
    };
  }
  return {'type': v.type, 'url': v.url.trim()};
}

class McpServerForm extends StatefulWidget {
  const McpServerForm({
    super.key,
    required this.scope,
    this.initial,
    required this.onSave,
    required this.onClose,
    this.onDelete,
  });
  final SectionScope scope;
  final McpFormValue? initial;
  final ValueChanged<McpFormValue> onSave;
  final VoidCallback onClose;

  /// Reference: the form carries the delete action when editing
  /// (common.delete, bottom-left). The section owns the confirm dialog.
  final VoidCallback? onDelete;
  @override
  State<McpServerForm> createState() => _McpServerFormState();
}

class _McpServerFormState extends State<McpServerForm> {
  late final McpFormValue v = widget.initial ?? McpFormValue();
  late final _name = TextEditingController(text: v.name);
  late final _command = TextEditingController(text: v.command);
  late final _args = TextEditingController(text: v.args);
  late final _url = TextEditingController(text: v.url);
  late final _timeout = TextEditingController(text: v.timeoutMs);
  late final _env = TextEditingController(text: v.env);
  late final _json = TextEditingController();
  bool _jsonMode = false;
  bool _envOpen = false;
  String? _jsonError;

  @override
  void dispose() {
    for (final c in [_name, _command, _args, _url, _timeout, _env, _json]) {
      c.dispose();
    }
    super.dispose();
  }

  void _sync() {
    v
      ..name = _name.text
      ..command = _command.text
      ..args = _args.text
      ..url = _url.text
      ..timeoutMs = _timeout.text
      ..env = _env.text;
  }

  bool get _valid =>
      _name.text.trim().isNotEmpty &&
      (v.type == 'stdio'
          ? _command.text.trim().isNotEmpty
          : _url.text.trim().isNotEmpty);

  /// form -> JSON draft, same keys as the original `formToJsonDraft`.
  String _toJson() {
    _sync();
    final m = <String, Object?>{
      v.type == 'stdio' ? 'command' : 'url': v.type == 'stdio'
          ? v.command
          : v.url,
      'type': v.type,
      if (v.type == 'stdio' && v.args.trim().isNotEmpty)
        'args': v.args.trim().split(RegExp(r'\s+')),
      if (v.timeoutMs.trim().isNotEmpty)
        'timeout': int.tryParse(v.timeoutMs.trim()) ?? v.timeoutMs,
    };
    return const JsonEncoder.withIndent(
      '  ',
    ).convert({v.name.isEmpty ? 'server' : v.name: m});
  }

  /// JSON draft -> form. Accepts `{name: {...}}` or `{mcpServers: {name: {...}}}`.
  bool _fromJson() {
    try {
      var o = jsonDecode(_json.text);
      if (o is! Map) throw const FormatException();
      if (o['mcpServers'] is Map) o = o['mcpServers'];
      final e = (o as Map).entries.first;
      final m = e.value as Map;
      _name.text = '${e.key}';
      final isUrl = m['url'] != null;
      v.type = isUrl ? 'sse' : 'stdio';
      _command.text = '${m['command'] ?? ''}';
      _url.text = '${m['url'] ?? ''}';
      final a = m['args'];
      _args.text = a is List ? a.join(' ') : '';
      _timeout.text = '${m['timeout'] ?? ''}';
      setState(() => _jsonError = null);
      return true;
    } catch (_) {
      setState(() => _jsonError = widget.scope.l.settingsMcpFormJsonParseError);
      return false;
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([_name, _command, _url, _json]),
    builder: (context, _) => _buildForm(context),
  );

  Widget _buildForm(BuildContext context) {
    final l = widget.scope.l;
    final editing = widget.initial != null;
    return SettingsFormPage(
      scope: widget.scope,
      title: editing
          ? l.settingsMcpFormEditTitle
          : l.settingsMcpFormCreateTitle,
      description: editing
          ? l.settingsMcpFormEditDescription
          : l.settingsMcpFormCreateDescription,
      backLabel: l.settingsMcpFormBackToList,
      canSave: _jsonMode ? _json.text.trim().isNotEmpty : _valid,
      onDelete: widget.onDelete,
      onClose: widget.onClose,
      onSave: () {
        if (_jsonMode && !_fromJson()) return;
        _sync();
        widget.onSave(v);
      },
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: SettingsSegmentedTabs<bool>(
            items: [
              (value: false, label: l.settingsMcpFormModeForm),
              (value: true, label: 'JSON'),
            ],
            value: _jsonMode,
            onChanged: (m) {
              if (m) {
                _json.text = _toJson();
                setState(() {
                  _jsonMode = true;
                  _jsonError = null;
                });
              } else if (_fromJson()) {
                setState(() => _jsonMode = false);
              }
            },
          ),
        ),
        settingsScopeField(
          widget.scope,
          v.workspace,
          editing ? null : (w) => setState(() => v.workspace = w),
        ),
        if (_jsonMode)
          SettingsFormField(
            label: l.settingsMcpFormFullConfig,
            controller: _json,
            mono: true,
            lines: 10,
            error: _jsonError,
          )
        else ...[
          SettingsFormField(
            label: l.settingsMcpFormName,
            controller: _name,
            hint: 'my-server',
          ),
          SettingsFormLabeled(
            label: l.settingsMcpFormType,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: SettingsSegmentedTabs<String>(
                items: [
                  (value: 'stdio', label: l.settingsMcpFormTypeStdio),
                  (value: 'sse', label: l.settingsMcpFormTypeSse),
                ],
                value: v.type,
                onChanged: (x) => setState(() => v.type = x),
              ),
            ),
          ),
          if (v.type == 'stdio') ...[
            SettingsFormField(
              label: l.settingsMcpFormCommand,
              controller: _command,
              mono: true,
              hint: 'npx',
            ),
            const SizedBox(height: 14),
            SettingsFormField(
              label: l.settingsMcpFormArgs,
              controller: _args,
              mono: true,
              hint: '-y @scope/server',
            ),
          ] else
            SettingsFormField(
              label: 'URL',
              controller: _url,
              mono: true,
              hint: 'https://example.com/mcp',
            ),
          SettingsFormField(
            label: l.settingsMcpFormTimeoutMs,
            controller: _timeout,
            mono: true,
            keyboardType: TextInputType.number,
          ),
          SettingsFormLabeled(
            label: l.settingsMcpFormProtocolVersion,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: SettingsSegmentedTabs<String>(
                items: [
                  (value: '', label: l.settingsMcpFormProtocolVersionAuto),
                  (
                    value: 'legacy',
                    label: l.settingsMcpFormProtocolVersionLegacy,
                  ),
                  (value: 'v2', label: l.settingsMcpFormProtocolVersionModern),
                ],
                value: v.protocol,
                onChanged: (x) => setState(() => v.protocol = x),
              ),
            ),
          ),
          SettingsPillStrip(
            child: InkWell(
              onTap: () => setState(() => _envOpen = !_envOpen),
              child: Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: 16,
                  vertical: 4,
                ),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Row(
                    children: [
                      Expanded(
                        child: Text(
                          v.type == 'stdio'
                              ? l.settingsMcpFormEnvOptional
                              : l.settingsMcpFormHeadersOptional,
                          style: context.typography.base.copyWith(
                            color: context.colors.foreground,
                          ),
                        ),
                      ),
                      Icon(
                        _envOpen ? Icons.expand_less : Icons.expand_more,
                        color: context.colors.foregroundSubtle,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          if (_envOpen)
            SettingsFormField(
              label: v.type == 'stdio'
                  ? l.settingsMcpFormEnvOptional
                  : l.settingsMcpFormHeadersOptional,
              controller: _env,
              mono: true,
              lines: 4,
              hint: v.type == 'stdio'
                  ? '{\n  "MY_API_KEY": "your-key"\n}'
                  : '{\n  "Authorization": "Bearer your-token"\n}',
            ),
        ],
      ],
    );
  }
}

// ----------------------------------------------------------- Command

class CommandFormValue {
  CommandFormValue({
    this.name = '',
    this.description = '',
    this.argumentHint = '',
    this.prompt = '',
    this.workspace = false,
  });
  String name, description, argumentHint, prompt;
  bool workspace;
}

class CommandForm extends StatefulWidget {
  const CommandForm({
    super.key,
    required this.scope,
    this.initial,
    required this.onSave,
    required this.onClose,
  });
  final SectionScope scope;
  final CommandFormValue? initial;
  final ValueChanged<CommandFormValue> onSave;
  final VoidCallback onClose;
  @override
  State<CommandForm> createState() => _CommandFormState();
}

class _CommandFormState extends State<CommandForm> {
  late final v = widget.initial ?? CommandFormValue();
  late final _name = TextEditingController(text: v.name);
  late final _desc = TextEditingController(text: v.description);
  late final _hint = TextEditingController(text: v.argumentHint);
  late final _prompt = TextEditingController(text: v.prompt);

  @override
  void dispose() {
    for (final c in [_name, _desc, _hint, _prompt]) {
      c.dispose();
    }
    super.dispose();
  }

  String? get _nameError {
    final n = _name.text.trim();
    if (n.isEmpty) return null;
    if (!RegExp(r'^[A-Za-z0-9_-]+$').hasMatch(n))
      return widget.scope.l.settingsCommandsFormValidationNameCharacters;
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final editing = widget.initial != null;
    return ListenableBuilder(
      listenable: Listenable.merge([_name, _prompt]),
      builder: (context, _) => SettingsFormPage(
        scope: widget.scope,
        title: editing ? l.settingsCommandsEdit : l.settingsCommandsAddNew,
        description: editing ? l.settingsCommandsEditDescription : null,
        canSave:
            _name.text.trim().isNotEmpty &&
            _nameError == null &&
            _prompt.text.trim().isNotEmpty,
        onClose: widget.onClose,
        onSave: () {
          v
            ..name = _name.text.trim()
            ..description = _desc.text.trim()
            ..argumentHint = _hint.text.trim()
            ..prompt = _prompt.text;
          widget.onSave(v);
        },
        children: [
          settingsScopeField(
            widget.scope,
            v.workspace,
            editing ? null : (w) => setState(() => v.workspace = w),
          ),
          SettingsFormField(
            label: l.settingsCommandsFormNameLabel,
            controller: _name,
            hint: l.settingsCommandsFormNamePlaceholder,
            mono: true,
            error: _nameError,
          ),
          SettingsFormField(
            label: l.settingsCommandsFormDescriptionLabel,
            controller: _desc,
            hint: l.settingsCommandsFormDescriptionPlaceholder,
          ),
          SettingsFormField(
            label: l.settingsCommandsFormArgumentHintLabel,
            controller: _hint,
            hint: l.settingsCommandsFormArgumentHintPlaceholder,
            mono: true,
          ),
          SettingsFormField(
            label: l.settingsCommandsFormPromptLabel,
            controller: _prompt,
            hint: l.settingsCommandsFormPromptPlaceholder,
            lines: 8,
          ),
        ],
      ),
    );
  }
}

// -------------------------------------------------------------- Hook

class HookFormValue {
  HookFormValue({
    this.event = 'PreToolUse',
    this.matcher = '',
    this.runner = 'command',
    this.command = '',
    this.timeout = '',
    this.workspace = false,
  });
  String event, matcher, runner, command, timeout;
  bool workspace;
}

const settingsHookEvents = [
  'PreToolUse',
  'PostToolUse',
  'UserPromptSubmit',
  'SessionStart',
  'SessionEnd',
  'Stop',
  'Notification',
];

class HookForm extends StatefulWidget {
  const HookForm({
    super.key,
    required this.scope,
    this.initial,
    required this.onSave,
    required this.onClose,
  });
  final SectionScope scope;
  final HookFormValue? initial;
  final ValueChanged<HookFormValue> onSave;
  final VoidCallback onClose;
  @override
  State<HookForm> createState() => _HookFormState();
}

class _HookFormState extends State<HookForm> {
  late final v = widget.initial ?? HookFormValue();
  late final _matcher = TextEditingController(text: v.matcher);
  late final _command = TextEditingController(text: v.command);
  late final _timeout = TextEditingController(text: v.timeout);

  @override
  void dispose() {
    for (final c in [_matcher, _command, _timeout]) {
      c.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final editing = widget.initial != null;
    return ListenableBuilder(
      listenable: _command,
      builder: (context, _) => SettingsFormPage(
        scope: widget.scope,
        title: editing ? l.settingsHooksEdit : l.settingsHooksAdd,
        backLabel: l.settingsHooksBackToList,
        canSave: _command.text.trim().isNotEmpty,
        onClose: widget.onClose,
        onSave: () {
          v
            ..matcher = _matcher.text.trim()
            ..command = _command.text.trim()
            ..timeout = _timeout.text.trim();
          widget.onSave(v);
        },
        children: [
          settingsScopeField(
            widget.scope,
            v.workspace,
            editing ? null : (w) => setState(() => v.workspace = w),
          ),
          SettingsFormLabeled(
            label: l.settingsHooksEvent,
            child: Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                for (final e in settingsHookEvents)
                  _ChoicePill(
                    label: e,
                    selected: v.event == e,
                    onTap: () => setState(() => v.event = e),
                  ),
              ],
            ),
          ),
          SettingsFormField(
            label: l.settingsHooksMatcher,
            controller: _matcher,
            hint: l.settingsHooksMatcherPlaceholder,
            helper: l.settingsHooksMatcherHint,
            mono: true,
          ),
          SettingsFormLabeled(
            label: l.settingsHooksType,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: SettingsSegmentedTabs<String>(
                items: [
                  (value: 'command', label: l.settingsHooksTypeCommand),
                  (value: 'process', label: l.settingsHooksTypeProcess),
                ],
                value: v.runner,
                onChanged: (x) => setState(() => v.runner = x),
              ),
            ),
          ),
          SettingsFormField(
            label: l.settingsHooksCommand,
            controller: _command,
            hint: l.settingsHooksCommandPlaceholder,
            mono: true,
            lines: 2,
          ),
          SettingsFormField(
            label: l.settingsHooksTimeout,
            controller: _timeout,
            mono: true,
            keyboardType: TextInputType.number,
            helper: l.settingsHooksTimeoutHint,
          ),
        ],
      ),
    );
  }
}

class _ChoicePill extends StatelessWidget {
  const _ChoicePill({
    required this.label,
    required this.selected,
    required this.onTap,
  });
  final String label;
  final bool selected;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      selected: selected,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Center(
            widthFactor: 1,
            child: Container(
              height: 32,
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 12),
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: selected ? c.selected : c.surface,
                borderRadius: BorderRadius.circular(999),
                border: Border.all(
                  color: selected
                      ? c.foregroundSubtle.withValues(alpha: 0.5)
                      : c.border,
                ),
              ),
              child: Text(
                label,
                style: context.typography.sm.copyWith(color: c.foreground),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
