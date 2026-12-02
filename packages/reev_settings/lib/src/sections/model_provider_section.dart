import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Model providers: real, editable fields (name, base URL, API key, API
/// format) and a model list with add/delete. Every write goes through the
/// controller hooks (`onProvider*`, `onModel*`) which the app wires to the
/// hub `provider-settings` channel; without a hook (tests, no hub) the edits
/// stay local so the screen still works.
class ModelProviderSection extends StatefulWidget {
  const ModelProviderSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<ModelProviderSection> createState() => _ModelProviderSectionState();
}

const _formats = <String, String>{
  'openai-chat-completions': 'Chat',
  'openai-responses': 'Responses',
  'anthropic-messages': 'Anthropic',
};

class _ModelProviderSectionState extends State<ModelProviderSection> {
  String? _selected;
  String? _loaded;
  String _format = 'openai-chat-completions';
  String? _error;
  bool _busy = false;
  final _name = TextEditingController();
  final _url = TextEditingController();
  final _key = TextEditingController();
  final _model = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    _url.dispose();
    _key.dispose();
    _model.dispose();
    super.dispose();
  }

  SettingsController get _c => widget.scope.c;

  void _load(ProviderItem p) {
    if (_loaded == p.id) return;
    _loaded = p.id;
    _name.text = p.name;
    _url.text = p.baseUrl;
    _key.clear();
    _model.clear();
    _format = _formats.containsKey(p.apiFormat)
        ? p.apiFormat
        : 'openai-chat-completions';
    _error = null;
  }

  Future<void> _run(Future<String?> Function()? hook, void Function() local) async {
    if (hook == null) {
      local();
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final err = await hook();
    if (!mounted) return;
    setState(() {
      _busy = false;
      _error = err;
    });
  }

  Future<void> _add() async {
    final draft = await showModalBottomSheet<ProviderDraft>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (_) => _AddProviderSheet(l: widget.scope.l),
    );
    if (draft == null || !mounted) return;
    await _run(
      _c.onProviderCreate == null ? null : () => _c.onProviderCreate!(draft),
      () => _c.update((s) {
        s.providers = [
          ...s.providers,
          ProviderItem(
            id: 'custom-${s.providers.length + 1}',
            name: draft.name,
            status: ProviderStatus.notConfigured,
            baseUrl: draft.baseUrl,
            apiFormat: draft.apiFormat,
            models: [if (draft.modelId.isNotEmpty) draft.modelId],
          ),
        ];
      }),
    );
  }

  Future<void> _editLabel(ProviderItem p, String modelId) async {
    final l = widget.scope.l;
    final label = await showDialog<String>(
      context: context,
      builder: (ctx) => _LabelDialog(
        l: l,
        modelId: modelId,
        initial: p.modelLabels[modelId] ?? '',
      ),
    );
    if (label == null || !mounted) return;
    await _run(
      _c.onModelLabel == null
          ? null
          : () => _c.onModelLabel!(p.id, modelId, label),
      () => _c.update((s) {
        s.providers = [
          for (final x in s.providers)
            if (x.id == p.id)
              ProviderItem(
                id: x.id,
                name: x.name,
                status: x.status,
                models: x.models,
                baseUrl: x.baseUrl,
                apiFormat: x.apiFormat,
                builtIn: x.builtIn,
                apiKeySet: x.apiKeySet,
                modelLabels: {
                  ...x.modelLabels,
                  if (label.isNotEmpty) modelId: label,
                }..removeWhere((k, _) => label.isEmpty && k == modelId),
              )
            else
              x,
        ];
      }),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final providers = _c.providers;
    final sel =
        providers.where((p) => p.id == _selected).firstOrNull ??
        providers.firstOrNull;
    if (sel != null) _load(sel);

    Widget nav() => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final p in providers)
          Padding(
            padding: const EdgeInsets.only(bottom: settingsStripGap),
            child: Semantics(
              button: true,
              selected: p.id == sel?.id,
              child: InkWell(
                borderRadius: BorderRadius.circular(12),
                onTap: () => setState(() => _selected = p.id),
                child: Container(
                  constraints: const BoxConstraints(
                    minHeight: ReevSpacing.minTouchTarget,
                  ),
                  padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
                  decoration: BoxDecoration(
                    color: p.id == sel?.id ? c.selected : c.card,
                    borderRadius: BorderRadius.circular(12),
                    border: Border.all(
                      color: p.id == sel?.id
                          ? c.foregroundSubtle.withValues(alpha: 0.5)
                          : c.border.withValues(alpha: 0.6),
                    ),
                  ),
                  child: Row(
                    children: [
                      SettingsStatusDot(
                        tone: switch (p.status) {
                          ProviderStatus.connected => SettingsTone.green,
                          ProviderStatus.error => SettingsTone.red,
                          ProviderStatus.notConfigured => SettingsTone.subtle,
                        },
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          p.name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: t.base.copyWith(color: c.foreground),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
      ],
    );

    Widget detail() {
      if (sel == null) {
        return SettingsEmpty(
          icon: Icons.inventory_2_outlined,
          title: l.settingsModelProviderEmptyState,
        );
      }
      final editable = !sel.builtIn;
      return Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    sel.name,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                if (sel.builtIn) SettingsBadge(l.settingsPluginPluginsBuiltIn),
              ],
            ),
            const SizedBox(height: 16),
            _ProviderField(
              label: l.settingsModelProviderName,
              controller: _name,
              hint: l.settingsModelProviderNamePlaceholder,
              enabled: editable,
            ),
            const SizedBox(height: 12),
            _ProviderField(
              label: l.settingsModelProviderBaseUrl,
              controller: _url,
              hint: l.settingsModelProviderBaseUrlPlaceholder,
              mono: true,
              enabled: editable,
              keyboard: TextInputType.url,
            ),
            const SizedBox(height: 12),
            Text(
              l.settingsModelProviderApiFormat,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 4),
            _FormatPicker(
              l: l,
              value: _format,
              onChanged: editable ? (v) => setState(() => _format = v) : null,
            ),
            const SizedBox(height: 12),
            _ProviderField(
              label: l.settingsModelProviderApiKey,
              controller: _key,
              hint: sel.apiKeySet
                  ? '••••••••••••'
                  : l.settingsModelProviderApiKeyPlaceholder,
              obscure: true,
              mono: true,
              enabled: editable,
            ),
            const SizedBox(height: 16),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                SettingsPillButton(
                  label: l.settingsModelProviderSave,
                  primary: true,
                  onPressed: !editable || _busy
                      ? null
                      : () => _run(
                          _c.onProviderSave == null
                              ? null
                              : () => _c.onProviderSave!(
                                  sel.id,
                                  ProviderDraft(
                                    name: _name.text.trim(),
                                    baseUrl: _url.text.trim(),
                                    apiKey: _key.text,
                                    apiFormat: _format,
                                  ),
                                ),
                          () => _c.update((s) {
                            s.providers = [
                              for (final p in s.providers)
                                if (p.id == sel.id)
                                  ProviderItem(
                                    id: p.id,
                                    name: _name.text.trim().isEmpty
                                        ? p.name
                                        : _name.text.trim(),
                                    status: p.status,
                                    models: p.models,
                                    baseUrl: _url.text.trim(),
                                    apiFormat: _format,
                                    apiKeySet:
                                        p.apiKeySet || _key.text.isNotEmpty,
                                  )
                                else
                                  p,
                            ];
                          }),
                        ),
                ),
                if (editable)
                  SettingsPillButton(
                    label: l.settingsModelProviderDelete,
                    onPressed: _busy
                        ? null
                        : () async {
                            await _run(
                              _c.onProviderDelete == null
                                  ? null
                                  : () => _c.onProviderDelete!(sel.id),
                              () => _c.update(
                                (s) => s.providers = [
                                  for (final p in s.providers)
                                    if (p.id != sel.id) p,
                                ],
                              ),
                            );
                            if (mounted) setState(() => _loaded = null);
                          },
                  ),
              ],
            ),
            if (_error != null) ...[
              const SizedBox(height: 8),
              Text(
                l.settingsModelProviderProviderSaveFailure(sel.name, _error!),
                style: t.base.copyWith(color: c.destructive),
              ),
            ],
            const SizedBox(height: 20),
            Text(
              l.settingsModelProviderModels,
              style: t.base.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w500,
              ),
            ),
            const SizedBox(height: 8),
            if (editable)
              Row(
                children: [
                  Expanded(
                    child: _ProviderField(
                      label: l.settingsModelProviderAddModel,
                      controller: _model,
                      hint: 'model-id',
                      mono: true,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Padding(
                    padding: const EdgeInsets.only(top: 22),
                    child: SettingsPillButton(
                      label: l.settingsModelProviderAddModel,
                      icon: Icons.add,
                      onPressed: _busy
                          ? null
                          : () async {
                              final id = _model.text.trim();
                              if (id.isEmpty) return;
                              await _run(
                                _c.onModelAdd == null
                                    ? null
                                    : () => _c.onModelAdd!(sel.id, id),
                                () => _c.update((s) {
                                  s.providers = [
                                    for (final p in s.providers)
                                      if (p.id == sel.id)
                                        p.copyWithModels([...p.models, id])
                                      else
                                        p,
                                  ];
                                }),
                              );
                              if (mounted) _model.clear();
                            },
                    ),
                  ),
                ],
              ),
            const SizedBox(height: 8),
            if (sel.models.isEmpty)
              Text(
                l.settingsModelProviderModelsEmpty,
                style: t.base.copyWith(color: c.foregroundSubtle),
              )
            else
              SettingsResourceGroup(
                title: l.settingsModelProviderModels,
                count: sel.models.length,
                children: [
                  for (final m in sel.models)
                    SettingsResourceRow(
                      title: sel.modelLabels[m] ?? m,
                      subtitle: sel.modelLabels[m] == null ? null : m,
                      trailing: editable
                          ? Row(mainAxisSize: MainAxisSize.min, children: [
                              IconButton(
                                tooltip: l.settingsModelProviderEditModel,
                                constraints: const BoxConstraints(
                                  minWidth: ReevSpacing.minTouchTarget,
                                  minHeight: ReevSpacing.minTouchTarget,
                                ),
                                icon: Icon(Icons.edit_outlined,
                                    color: c.foregroundSubtle),
                                onPressed: _busy
                                    ? null
                                    : () => _editLabel(sel, m),
                              ),
                              IconButton(
                              tooltip: l.settingsModelProviderDelete,
                              constraints: const BoxConstraints(
                                minWidth: ReevSpacing.minTouchTarget,
                                minHeight: ReevSpacing.minTouchTarget,
                              ),
                              icon: Icon(
                                Icons.delete_outline,
                                color: c.foregroundSubtle,
                              ),
                              onPressed: _busy
                                  ? null
                                  : () => _run(
                                      _c.onModelDelete == null
                                          ? null
                                          : () => _c.onModelDelete!(sel.id, m),
                                      () => _c.update((s) {
                                        s.providers = [
                                          for (final p in s.providers)
                                            if (p.id == sel.id)
                                              p.copyWithModels([
                                                for (final x in p.models)
                                                  if (x != m) x,
                                              ])
                                            else
                                              p,
                                        ];
                                      }),
                                    ),
                              ),
                            ])
                          : null,
                    ),
                ],
              ),
          ],
        ),
      );
    }

    final header = ResourceSectionHeader(
      description: l.settingsModelProviderDescription,
      actions: SettingsResourceHeaderActions(
        onRefresh: () async {
          final r = _c.onProvidersRefresh;
          if (r != null) {
            await r();
          } else {
            _c.update((_) {});
          }
        },
        refreshLabel: l.settingsModelProviderRefresh,
        newLabel: l.settingsModelProviderAddProviderAction,
        onNew: _busy ? null : _add,
      ),
    );
    if (providers.isEmpty) {
      return SectionStack(
        gap: 16,
        children: [
          header,
          if (_error != null)
            Text(
              l.settingsModelProviderProviderSaveFailure('', _error!),
              style: t.base.copyWith(color: c.destructive),
            ),
          Padding(
            padding: const EdgeInsets.all(8),
            child: Text(
              l.settingsModelProviderEmptyState,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
          ),
        ],
      );
    }
    return SectionStack(
      gap: 16,
      children: [
        header,
        LayoutBuilder(
          builder: (context, box) {
            final card = DecoratedBox(
              decoration: BoxDecoration(
                color: c.card,
                borderRadius: BorderRadius.circular(12),
                border: Border.all(color: c.border.withValues(alpha: 0.6)),
              ),
              child: detail(),
            );
            if (box.maxWidth >= 768) {
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(width: 224, child: nav()),
                  const SizedBox(width: 12),
                  Expanded(child: card),
                ],
              );
            }
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [nav(), const SizedBox(height: 8), card],
            );
          },
        ),
      ],
    );
  }
}

/// A real, editable text field in the settings input style.
class _ProviderField extends StatelessWidget {
  const _ProviderField({
    required this.label,
    required this.controller,
    this.hint,
    this.mono = false,
    this.obscure = false,
    this.enabled = true,
    this.keyboard,
  });
  final String label;
  final TextEditingController controller;
  final String? hint;
  final bool mono, obscure, enabled;
  final TextInputType? keyboard;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final style = (mono ? t.monoBase : t.base).copyWith(color: c.foreground);
    OutlineInputBorder border(Color col) => OutlineInputBorder(
      borderRadius: context.shape.lgRadius,
      borderSide: BorderSide(color: col),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(label, style: t.base.copyWith(color: c.foregroundSubtle)),
        const SizedBox(height: 4),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
          child: TextField(
            controller: controller,
            enabled: enabled,
            obscureText: obscure,
            enableSuggestions: !obscure && !mono,
            autocorrect: !obscure && !mono,
            keyboardType: keyboard ?? TextInputType.text,
            // URLs, keys and ids are always left-to-right.
            textDirection: mono ? TextDirection.ltr : null,
            style: style,
            decoration: InputDecoration(
              isDense: true,
              filled: true,
              fillColor: c.input,
              hintText: hint,
              hintStyle: style.copyWith(color: c.foregroundSubtle),
              contentPadding: const EdgeInsetsDirectional.symmetric(
                horizontal: 12,
                vertical: 14,
              ),
              border: border(c.inputBorder),
              enabledBorder: border(c.inputBorder),
              disabledBorder: border(c.inputBorder),
              focusedBorder: border(c.foregroundSubtle),
            ),
          ),
        ),
      ],
    );
  }
}

class _FormatPicker extends StatelessWidget {
  const _FormatPicker({required this.l, required this.value, required this.onChanged});
  final ReevL10n l;
  final String value;
  final ValueChanged<String>? onChanged;
  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 8,
    children: [
      for (final e in _formats.entries)
        SettingsPillButton(
          label: switch (e.key) {
            'openai-responses' => l.settingsModelProviderApiFormatShortResponses,
            'anthropic-messages' => l.settingsModelProviderApiFormatShortAnthropicMessages,
            _ => l.settingsModelProviderApiFormatShortChatCompletions,
          },
          primary: e.key == value,
          onPressed: onChanged == null ? null : () => onChanged!(e.key),
        ),
    ],
  );
}

class _AddProviderSheet extends StatefulWidget {
  const _AddProviderSheet({required this.l});
  final ReevL10n l;
  @override
  State<_AddProviderSheet> createState() => _AddProviderSheetState();
}

class _AddProviderSheetState extends State<_AddProviderSheet> {
  final _name = TextEditingController();
  final _url = TextEditingController();
  final _key = TextEditingController();
  final _model = TextEditingController();
  String _format = 'openai-chat-completions';
  @override
  void dispose() {
    _name.dispose();
    _url.dispose();
    _key.dispose();
    _model.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.l;
    final c = context.colors;
    final t = context.typography;
    return Padding(
      padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              l.settingsModelProviderAddProviderTitle,
              style: t.lg.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: 4),
            Text(
              l.settingsModelProviderAddProviderDescription,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 16),
            ListenableBuilder(
              listenable: Listenable.merge([_name, _url]),
              builder: (_, _) => const SizedBox.shrink(),
            ),
            _ProviderField(
              label: l.settingsModelProviderName,
              controller: _name,
              hint: l.settingsModelProviderNamePlaceholder,
            ),
            const SizedBox(height: 12),
            _ProviderField(
              label: l.settingsModelProviderBaseUrl,
              controller: _url,
              hint: l.settingsModelProviderBaseUrlPlaceholder,
              mono: true,
              keyboard: TextInputType.url,
            ),
            const SizedBox(height: 12),
            Text(
              l.settingsModelProviderApiFormat,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 4),
            _FormatPicker(
              l: l,
              value: _format,
              onChanged: (v) => setState(() => _format = v),
            ),
            const SizedBox(height: 12),
            _ProviderField(
              label: l.settingsModelProviderApiKey,
              controller: _key,
              hint: l.settingsModelProviderApiKeyPlaceholder,
              obscure: true,
              mono: true,
            ),
            const SizedBox(height: 12),
            _ProviderField(
              label: l.settingsModelProviderAddModel,
              controller: _model,
              hint: 'model-id',
              mono: true,
            ),
            const SizedBox(height: 16),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                SettingsPillButton(
                  label: l.settingsModelProviderCancel,
                  onPressed: () => Navigator.of(context).pop(),
                ),
                const SizedBox(width: 8),
                ListenableBuilder(
                  listenable: Listenable.merge([_name, _url]),
                  builder: (_, _) => SettingsPillButton(
                    label: l.settingsModelProviderAddProviderAction,
                    primary: true,
                    onPressed:
                        (_name.text.trim().isNotEmpty &&
                            _url.text.trim().isNotEmpty)
                        ? () => Navigator.of(context).pop(
                            ProviderDraft(
                              name: _name.text.trim(),
                              baseUrl: _url.text.trim(),
                              apiKey: _key.text,
                              apiFormat: _format,
                              modelId: _model.text.trim(),
                            ),
                          )
                        : null,
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Owns its controller so it is disposed with the dialog, after the close
/// animation (disposing right after pop crashes the fading TextField).
class _LabelDialog extends StatefulWidget {
  const _LabelDialog({required this.l, required this.modelId, required this.initial});
  final ReevL10n l;
  final String modelId, initial;
  @override
  State<_LabelDialog> createState() => _LabelDialogState();
}

class _LabelDialogState extends State<_LabelDialog> {
  late final _ctrl = TextEditingController(text: widget.initial);
  @override
  void dispose() {
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.l;
    return AlertDialog(
      title: Text(l.settingsModelProviderEditModel),
      content: TextField(
        controller: _ctrl,
        autofocus: true,
        decoration: InputDecoration(
          labelText: l.settingsModelProviderName,
          hintText: widget.modelId,
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(context).pop(),
          child: Text(l.settingsModelProviderCancel),
        ),
        TextButton(
          onPressed: () => Navigator.of(context).pop(_ctrl.text.trim()),
          child: Text(l.settingsModelProviderSave),
        ),
      ],
    );
  }
}
