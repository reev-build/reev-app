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

/// Transports the reference form offers (mcpSettingsShared.ts FormState).
const mcpTransportTypes = ['stdio', 'sse', 'http', 'streamableHttp'];

class McpFormValue {
  McpFormValue({
    this.name = '',
    this.type = 'stdio',
    this.command = '',
    this.args = '',
    this.url = '',
    this.headers = '',
    this.timeoutMs = '',
    this.protocol = '',
    this.env = '',
    this.oauth = '',
    this.workspace = false,
    this.config,
  });
  String name, type, command, args, url, headers, timeoutMs, protocol, env;

  /// Authorization config as JSON text (reference keeps it hidden and
  /// round-trips it; there is no form control for it).
  String oauth;
  bool workspace;

  /// Raw config the form was opened with; [mcpFormConfig] merges over it
  /// so keys the form does not show survive the round-trip.
  Map<String, Object?>? config;
}

/// Parses an env / headers / oauth JSON text field. Null when empty or
/// invalid; [mcpJsonFieldValid] blocks save on invalid text, so a null
/// here only ever means "not set".
Map<String, Object?>? _jsonObject(String text) {
  final t = text.trim();
  if (t.isEmpty) return null;
  try {
    final v = jsonDecode(t);
    if (v is Map) return v.cast<String, Object?>();
  } catch (_) {}
  return null;
}

/// Save-time validation for the JSON text fields (reference: invalid JSON
/// is ignored while typing and rejected on save).
bool mcpJsonFieldValid(String text) {
  final t = text.trim();
  if (t.isEmpty) return true;
  try {
    return jsonDecode(t) is Map;
  } catch (_) {
    return false;
  }
}

/// config map -> form value (reference serverToForm in mcpSettingsShared.ts):
/// type inference (sse / streamableHttp / stdio when a command is set, else
/// http), env, headers and oauth as pretty JSON text, timeoutMs kept (the
/// legacy `timeout` key is accepted on read), unknown protocolVersion
/// values normalized to unset (= auto). The raw [config] rides along so
/// [mcpFormConfig] can preserve keys the form does not show.
McpFormValue mcpFormFromConfig(String name, Map config, {bool workspace = false}) {
  String str(String k) => '${config[k] ?? ''}';
  String jsonText(String k) {
    final v = config[k];
    if (v is Map && v.isNotEmpty) {
      return const JsonEncoder.withIndent('  ').convert(v);
    }
    return '';
  }

  final t = str('type');
  final type = t == 'sse'
      ? 'sse'
      : t == 'streamableHttp'
          ? 'streamableHttp'
          : str('command').isNotEmpty
              ? 'stdio'
              : 'http';
  final timeout = config['timeoutMs'] ?? config['timeout'];
  final pv = config['protocolVersion'];
  final a = config['args'];
  return McpFormValue(
    name: name,
    type: type,
    command: str('command'),
    args: a is List ? a.join(' ') : str('args'),
    url: str('url'),
    headers: jsonText('headers'),
    env: jsonText('env'),
    oauth: jsonText('oauth'),
    timeoutMs: timeout is num
        ? '${timeout.toInt()}'
        : int.tryParse('$timeout'.trim()) != null
            ? '$timeout'.trim()
            : '',
    protocol: pv == 'legacy' ? 'legacy' : pv == '2026-07-28' ? '2026-07-28' : '',
    workspace: workspace,
    config: config.cast<String, Object?>(),
  );
}

/// Form value -> mcp-sync server config object (reference formToConfig in
/// mcpSettingsShared.ts): stdio {type, command, args, env?, timeoutMs?,
/// protocolVersion?} or remote {type, url, headers?, oauth?, timeoutMs?,
/// protocolVersion?}. Starts from the raw config the form was opened with
/// and rewrites only the keys the form owns, so unknown keys survive.
Map<String, Object?> mcpFormConfig(McpFormValue v) {
  final out = <String, Object?>{...?v.config};
  // Keys the form owns are rewritten from the current values below;
  // `timeout` is the legacy alias of timeoutMs and never written back.
  for (final k in const [
    'type',
    'command',
    'args',
    'env',
    'url',
    'headers',
    'oauth',
    'timeoutMs',
    'timeout',
    'protocolVersion',
  ]) {
    out.remove(k);
  }
  final parsedTimeout = int.tryParse(v.timeoutMs.trim());
  final timeoutMs =
      parsedTimeout != null && parsedTimeout > 0 ? parsedTimeout : null;
  final protocol = switch (v.protocol) {
    'legacy' => 'legacy',
    '2026-07-28' || 'v2' => '2026-07-28',
    _ => null,
  };
  out['type'] = v.type;
  if (v.type == 'stdio') {
    out['command'] = v.command.trim();
    out['args'] = v.args.trim().isEmpty
        ? <String>[]
        : v.args.trim().split(RegExp(r'\s+'));
    final env = _jsonObject(v.env);
    if (env != null) out['env'] = env;
  } else {
    out['url'] = v.url.trim();
    final headers = _jsonObject(v.headers);
    if (headers != null) out['headers'] = headers;
    final oauth = _jsonObject(v.oauth);
    if (oauth != null) out['oauth'] = oauth;
  }
  if (timeoutMs != null) out['timeoutMs'] = timeoutMs;
  if (protocol != null) out['protocolVersion'] = protocol;
  return out;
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
  // An edit opened with the raw config preloads every field from it
  // (reference serverToForm), so headers, env, oauth, timeoutMs and
  // protocolVersion survive an edit instead of being reset to empty.
  late final McpFormValue v = widget.initial?.config != null
      ? mcpFormFromConfig(
          widget.initial!.name,
          widget.initial!.config!,
          workspace: widget.initial!.workspace,
        )
      : (widget.initial ?? McpFormValue());
  late final _name = TextEditingController(text: v.name);
  late final _command = TextEditingController(text: v.command);
  late final _args = TextEditingController(text: v.args);
  late final _url = TextEditingController(text: v.url);
  late final _headers = TextEditingController(text: v.headers);
  late final _timeout = TextEditingController(text: v.timeoutMs);
  late final _env = TextEditingController(text: v.env);
  late final _json = TextEditingController();
  bool _jsonMode = false;
  bool _envOpen = false;
  String? _jsonError;

  @override
  void dispose() {
    for (final c in [
      _name,
      _command,
      _args,
      _url,
      _headers,
      _timeout,
      _env,
      _json,
    ]) {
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
      ..headers = _headers.text
      ..timeoutMs = _timeout.text
      ..env = _env.text;
  }

  bool get _valid =>
      _name.text.trim().isNotEmpty &&
      (v.type == 'stdio'
          ? _command.text.trim().isNotEmpty
          : _url.text.trim().isNotEmpty) &&
      mcpJsonFieldValid(_env.text) &&
      mcpJsonFieldValid(_headers.text);

  /// form -> JSON draft (reference formToJsonDraft): the full config the
  /// save path writes, under the server name.
  String _toJson() {
    _sync();
    final name = v.name.trim().isEmpty ? 'my-mcp-server' : v.name.trim();
    return const JsonEncoder.withIndent(
      '  ',
    ).convert({name: mcpFormConfig(v)});
  }

  /// JSON draft -> form (reference jsonDraftToForm): accepts
  /// `{name: {...}}`, `{mcpServers: {name: {...}}}` or a bare config object;
  /// timeoutMs, oauth and protocolVersion survive the trip through the
  /// form instead of being swallowed.
  bool _fromJson() {
    try {
      var o = jsonDecode(_json.text);
      if (o is! Map) throw const FormatException();
      String name = v.name.trim();
      Object? config = o;
      Map? wrapper = o['mcpServers'] is Map ? o['mcpServers'] as Map : null;
      wrapper ??= (o['type'] == null &&
              o['command'] == null &&
              o['url'] == null &&
              o.entries.where((e) => e.value is Map).length == 1)
          ? o
          : null;
      if (wrapper != null) {
        final entries = wrapper.entries.where((e) => e.value is Map).toList();
        if (entries.length != 1) throw const FormatException();
        name = '${entries.single.key}';
        config = entries.single.value;
      }
      if (config is! Map) throw const FormatException();
      final next = mcpFormFromConfig(
        name.isEmpty ? 'my-mcp-server' : name,
        config,
        workspace: v.workspace,
      );
      v
        ..name = next.name
        ..type = next.type
        ..command = next.command
        ..args = next.args
        ..url = next.url
        ..headers = next.headers
        ..env = next.env
        ..oauth = next.oauth
        ..timeoutMs = next.timeoutMs
        ..protocol = next.protocol
        ..config = next.config;
      _name.text = next.name;
      _command.text = next.command;
      _args.text = next.args;
      _url.text = next.url;
      _headers.text = next.headers;
      _timeout.text = next.timeoutMs;
      _env.text = next.env;
      setState(() => _jsonError = null);
      return true;
    } catch (_) {
      setState(() => _jsonError = widget.scope.l.settingsMcpFormJsonParseError);
      return false;
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([_name, _command, _url, _headers, _env, _json]),
    builder: (context, _) => _buildForm(context),
  );

  /// Reference paste hint under the JSON textarea
  /// (settings.mcp.form.pasteHintPrefix {name:{...}} pasteHintMiddle
  /// {"mcpServers":{...}} pasteHintSuffix), the two sample shapes in mono.
  /// The samples carry LTR isolates so they read the same in Arabic.
  Widget _pasteHint() {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final mono = t.sm.copyWith(color: c.foreground, fontFamily: 'monospace');
    return Padding(
      padding: const EdgeInsetsDirectional.only(top: 8),
      child: Text.rich(
        TextSpan(
          style: t.sm.copyWith(color: c.foregroundSubtle),
          children: [
            TextSpan(text: '${l.settingsMcpFormPasteHintPrefix} '),
            TextSpan(text: '\u2066{"server-name": {...}}\u2069', style: mono),
            TextSpan(text: ' ${l.settingsMcpFormPasteHintMiddle} '),
            TextSpan(
              text: '\u2066{"mcpServers": {"server-name": {...}}}\u2069',
              style: mono,
            ),
            TextSpan(text: l.settingsMcpFormPasteHintSuffix),
          ],
        ),
      ),
    );
  }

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
        if (_jsonMode) ...[
          SettingsFormField(
            label: l.settingsMcpFormFullConfig,
            controller: _json,
            mono: true,
            lines: 10,
            error: _jsonError,
          ),
          _pasteHint(),
        ] else ...[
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
                  // No l10n keys exist for the two HTTP transports yet;
                  // Latin protocol names, like the JSON tab label.
                  (value: 'http', label: 'HTTP'),
                  (value: 'streamableHttp', label: 'Streamable HTTP'),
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
                  (
                    value: '2026-07-28',
                    label: l.settingsMcpFormProtocolVersionModern,
                  ),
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
              controller: v.type == 'stdio' ? _env : _headers,
              mono: true,
              lines: 4,
              error:
                  (v.type == 'stdio'
                          ? mcpJsonFieldValid(_env.text)
                          : mcpJsonFieldValid(_headers.text))
                      ? null
                      : l.settingsMcpFormJsonParseError,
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
    this.onDelete,
  });
  final SectionScope scope;
  final CommandFormValue? initial;

  /// Returns an error text to show, or null when saved (subagent pattern:
  /// the hub write runs in the section's callback and its error lands here).
  final Future<String?> Function(CommandFormValue v) onSave;
  final VoidCallback onClose;

  /// Edit only; the form runs the confirm dialog (reference CommandForm
  /// footer delete) and returns an error text or null when deleted.
  final Future<String?> Function()? onDelete;
  @override
  State<CommandForm> createState() => _CommandFormState();
}

class _CommandFormState extends State<CommandForm> {
  late final v = widget.initial ?? CommandFormValue();
  late final _name = TextEditingController(text: v.name);
  late final _desc = TextEditingController(text: v.description);
  late final _hint = TextEditingController(text: v.argumentHint);
  late final _prompt = TextEditingController(text: v.prompt);
  bool _saving = false;
  String? _saveError;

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
    if (!RegExp(r'^[A-Za-z0-9_-]+$').hasMatch(n)) {
      return widget.scope.l.settingsCommandsFormValidationNameCharacters;
    }
    if (n.length > 50) {
      return widget.scope.l.settingsCommandsFormValidationNameLength('50', '1');
    }
    return null;
  }

  Future<void> _save() async {
    setState(() {
      _saving = true;
      _saveError = null;
    });
    v
      ..name = _name.text.trim()
      ..description = _desc.text.trim()
      ..argumentHint = _hint.text.trim()
      ..prompt = _prompt.text;
    final err = await widget.onSave(v);
    if (!mounted) return;
    setState(() {
      _saving = false;
      _saveError = err;
    });
  }

  Future<void> _delete() async {
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsCommandsDeleteTitle),
        content: Text(l.settingsCommandsDeleteDescription(_name.text.trim())),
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
      _saveError = err;
    });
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
            !_saving &&
            _name.text.trim().isNotEmpty &&
            _nameError == null &&
            _prompt.text.trim().isNotEmpty,
        onClose: widget.onClose,
        onSave: _save,
        onDelete: widget.onDelete == null ? null : _delete,
        children: [
          if (_saveError != null)
            Text(
              _saveError!,
              style: context.typography.sm.copyWith(
                color: context.colors.destructive,
              ),
            ),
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
    this.type = 'process',
    this.command = '',
    this.args = '',
    this.shell = '',
    this.runAsync = false,
    this.timeout = '',
    this.statusMessage = '',
    this.customJson = '',
    this.workspace = false,
    this.enabled = true,
  });
  String event, matcher, type, command, args, shell, timeout, statusMessage,
      customJson;
  bool runAsync, workspace, enabled;
}

/// Reference HookForm HOOK_EVENTS: SessionEnd and Notification do not exist
/// there; PermissionRequest and PostToolUseFailure do.
const settingsHookEvents = [
  'SessionStart',
  'UserPromptSubmit',
  'PreToolUse',
  'PermissionRequest',
  'PostToolUse',
  'PostToolUseFailure',
  'Stop',
];

class HookForm extends StatefulWidget {
  const HookForm({
    super.key,
    required this.scope,
    this.initial,
    required this.onSave,
    required this.onClose,
    this.onDelete,
  });
  final SectionScope scope;
  final HookFormValue? initial;

  /// Returns an error text to show, or null when saved.
  final Future<String?> Function(HookFormValue v) onSave;
  final VoidCallback onClose;

  /// Edit only; the form runs the confirm dialog and returns an error text
  /// or null when deleted.
  final Future<String?> Function()? onDelete;
  @override
  State<HookForm> createState() => _HookFormState();
}

class _HookFormState extends State<HookForm> {
  late final v = widget.initial ?? HookFormValue();
  late final _matcher = TextEditingController(text: v.matcher);
  late final _command = TextEditingController(text: v.command);
  late final _args = TextEditingController(text: v.args);
  late final _shell = TextEditingController(text: v.shell);
  late final _timeout = TextEditingController(text: v.timeout);
  late final _status = TextEditingController(text: v.statusMessage);
  late final _custom = TextEditingController(text: v.customJson);
  bool _saving = false;
  String? _saveError;

  @override
  void dispose() {
    for (final c in [
      _matcher,
      _command,
      _args,
      _shell,
      _timeout,
      _status,
      _custom,
    ]) {
      c.dispose();
    }
    super.dispose();
  }

  /// Reference custom JSON validation: empty is fine, otherwise it must be
  /// a JSON object (not an array, not a scalar).
  String? get _customError {
    final t = _custom.text.trim();
    if (t.isEmpty) return null;
    final l = widget.scope.l;
    Object? parsed;
    try {
      parsed = jsonDecode(t);
    } catch (_) {
      return l.settingsHooksCustomJsonParseError;
    }
    if (parsed is! Map) return l.settingsHooksCustomJsonObjectError;
    return null;
  }

  Future<void> _save() async {
    setState(() {
      _saving = true;
      _saveError = null;
    });
    v
      ..matcher = _matcher.text.trim()
      ..command = _command.text.trim()
      ..args = _args.text
      ..shell = _shell.text.trim()
      ..timeout = _timeout.text.trim()
      ..statusMessage = _status.text.trim()
      ..customJson = _custom.text.trim();
    final err = await widget.onSave(v);
    if (!mounted) return;
    setState(() {
      _saving = false;
      _saveError = err;
    });
  }

  Future<void> _delete() async {
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsHooksDelete),
        content: Text(l.settingsHooksDeleteDescription(v.event)),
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
      _saveError = err;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final editing = widget.initial != null;
    return ListenableBuilder(
      listenable: Listenable.merge([_command, _custom]),
      builder: (context, _) => SettingsFormPage(
        scope: widget.scope,
        title: editing ? l.settingsHooksEdit : l.settingsHooksAdd,
        backLabel: l.settingsHooksBackToList,
        canSave:
            !_saving &&
            _command.text.trim().isNotEmpty &&
            _customError == null,
        onClose: widget.onClose,
        onSave: _save,
        onDelete: widget.onDelete == null ? null : _delete,
        children: [
          if (_saveError != null)
            Text(
              _saveError!,
              style: context.typography.sm.copyWith(
                color: context.colors.destructive,
              ),
            ),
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
                  (value: 'process', label: l.settingsHooksTypeProcess),
                  (value: 'command', label: l.settingsHooksTypeCommand),
                ],
                value: v.type,
                onChanged: (x) => setState(() => v.type = x),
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
          // Reference: process runners take args (one per line); command
          // runners take a shell override and an async switch.
          if (v.type == 'process')
            SettingsFormField(
              label: l.settingsHooksArgs,
              controller: _args,
              hint: l.settingsHooksArgsPlaceholder,
              helper: l.settingsHooksArgsHint,
              mono: true,
              lines: 4,
            )
          else ...[
            SettingsFormField(
              label: l.settingsHooksShell,
              controller: _shell,
              hint: l.settingsHooksShellPlaceholder,
              mono: true,
            ),
            SettingsFormLabeled(
              label: l.settingsHooksAsync,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: SettingsSwitch(
                  value: v.runAsync,
                  label: l.settingsHooksAsync,
                  onChanged: (x) => setState(() => v.runAsync = x),
                ),
              ),
            ),
          ],
          // Reference advanced section: timeout, status message, custom JSON.
          SettingsFormField(
            label: l.settingsHooksTimeout,
            controller: _timeout,
            mono: true,
            keyboardType: TextInputType.number,
            helper: l.settingsHooksTimeoutHint,
          ),
          SettingsFormField(
            label: l.settingsHooksStatusMessage,
            controller: _status,
            hint: l.settingsHooksStatusMessagePlaceholder,
          ),
          SettingsFormField(
            label: l.settingsHooksCustomJson,
            controller: _custom,
            mono: true,
            lines: 4,
            error: _customError,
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
