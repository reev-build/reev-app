import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';
import 'provider_catalog.dart';
import 'reasoning_map.dart';

/// Model providers, redesigned to the z.ai reference structure
/// (packages/ui/src/settings/model-provider-section/, adapted to mobile):
/// description + refresh + add-provider header, then one card split into a
/// 56pt provider icon rail (group headers are hidden on mobile in the
/// reference) and a detail pane. The detail pane keeps every reference
/// control: editable name, base URL, API format, masked API key with
/// visibility toggle and "Get API key" link, provider enable/disable,
/// model discovery, and a sortable model list whose rows carry a context
/// window badge, enable toggle, edit, test and delete. Add-provider opens
/// the reference's template picker (official group first, then other
/// templates, then a custom endpoint). The model editor sheet is the
/// reference's ProviderModelMetadataDialog: id, display name, context
/// window, max output tokens, input modalities (text required; output is
/// text-only), and an advanced section with ordered reasoning levels and a
/// reasoning parameter mapping.
///
/// Smart configuration is the reference's ModelSmartConfigSwitch
/// (ProviderModelMetadataDialogActions.tsx:57 @82a618d4) over
/// `useRecommendedConfigValue`: the model's recommended values are resolved
/// from its id, base URL and API format by the host, a field the user edits
/// stops following them, and the switch decides whether the rest are applied
/// at all. The editor asks for that baseline on open (resolveModelConfig) and
/// writes only what the user decided. Template prefill -> API key ->
/// model-list fetch is a separate flow: it is what the picker plus Discover
/// models build. Every write goes through optional
/// SettingsController hooks (`onProvider*`, `onModel*`, `onModelsDiscover`);
/// without a hook the edit stays local so the screen still works.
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
  'google-liveapi': 'Google Live',
};

const _modalities = <String>['text', 'image', 'video', 'audio', 'pdf'];

class _ModelProviderSectionState extends State<ModelProviderSection> {
  String? _selected;
  String? _loaded;
  String _format = 'openai-chat-completions';
  bool _audio = false;
  String? _error;
  bool _busy = false;
  bool _picker = false;
  // Create failure, shown in the picker itself (the old card-level _error was
  // invisible below the fold and showed up later on an unrelated provider).
  String? _createError;
  bool _keyVisible = false;
  final Set<String> _testing = {};
  String? _testFeedback;
  bool _testOk = false;
  // Provider-level connection test: runs against the values in the fields
  // (unsaved draft included), so it works before the provider has any model.
  bool _connTesting = false;
  String? _connFeedback;
  bool _connOk = false;
  final _name = TextEditingController();
  final _url = TextEditingController();
  final _key = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    _url.dispose();
    _key.dispose();
    super.dispose();
  }

  SettingsController get _c => widget.scope.c;

  void _load(ProviderItem p) {
    if (_loaded == p.id) return;
    _loaded = p.id;
    _name.text = p.name;
    _url.text = p.baseUrl;
    _key.clear();
    _keyVisible = false;
    // An unrecognised stored type (e.g. google-liveapi) is kept as is, never
    // rewritten to Chat: Save writes _format back unchanged.
    // 'OpenAI' is ProviderItem's constructor default (a label, not a hub
    // type), so it and an empty value map to Chat.
    _format = p.apiFormat.isEmpty || p.apiFormat == 'OpenAI'
        ? 'openai-chat-completions'
        : p.apiFormat;
    _audio = p.audioTranscription;
    _error = null;
  }

  void _mutateProvider(String id, ProviderItem Function(ProviderItem) f) {
    _c.update((s) {
      s.providers = [
        for (final p in s.providers)
          if (p.id == id) f(p) else p,
      ];
    });
  }

  Future<void> _run(
    Future<String?> Function()? hook,
    void Function() local,
  ) async {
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

  String _initials(String name) {
    final trimmed = name.trim();
    if (trimmed.isEmpty) return '?';
    return trimmed.characters.first.toUpperCase();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final providers = _c.providers;
    // A selection that names a provider no longer in the list must not turn
    // into another provider's page: every write from a page goes to the
    // provider it shows, so showing the first one under a stale selection
    // sends the user's edits to a provider they did not pick. No selection at
    // all is the legitimate default (the first provider).
    final selectedMissing =
        _selected != null && !providers.any((p) => p.id == _selected);
    final sel = selectedMissing
        ? null
        : providers.where((p) => p.id == _selected).firstOrNull ??
              providers.firstOrNull;
    if (sel != null && !_picker) _load(sel);

    return SectionStack(
      children: [
        ResourceSectionHeader(
          description: l.settingsModelProviderDescription,
          actions: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SettingsPillButton(
                label: l.settingsModelProviderRefresh,
                icon: Icons.refresh,
                onPressed: _busy
                    ? null
                    : () async {
                        final hook = _c.onProvidersRefresh;
                        if (hook == null) return;
                        setState(() => _busy = true);
                        await hook();
                        if (mounted) setState(() => _busy = false);
                      },
              ),
              const SizedBox(width: 8),
              SettingsPillButton(
                label: l.settingsModelProviderAdd,
                icon: Icons.add,
                primary: true,
                onPressed: () => setState(() {
                  _picker = true;
                  _createError = null;
                }),
              ),
            ],
          ),
        ),
        Container(
          decoration: BoxDecoration(
            color: c.card,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: c.border),
          ),
          clipBehavior: Clip.antiAlias,
          child: LayoutBuilder(
            builder: (ctx, cons) {
              // Reference: icon rail collapses to 56px below md, 224px with
              // provider names at md and up. That 56pt column is still a column
              // beside the detail, and on a phone it takes the width the detail
              // does not have - the providers run down the side of a screen
              // that has no side to spare. Below md the list therefore runs
              // along the top instead, and the detail keeps the whole width.
              final wide = cons.maxWidth >= 620;
              final pane = _picker
                  ? _templatePicker()
                  : sel == null
                  ? (providers.isEmpty
                        ? SettingsEmpty(
                            icon: Icons.inventory_2_outlined,
                            title: l.settingsModelProviderEmptyState,
                          )
                        // Providers exist but the selected one is gone: an
                        // empty pane until the user picks from the list, never
                        // a different provider's models.
                        : const SizedBox.shrink())
                  : _detail(sel);
              if (!wide) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (providers.isNotEmpty) _navStrip(providers, sel),
                    pane,
                  ],
                );
              }
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  // No providers: the rail would be an empty 200pt column, and its end
                  // border draws a stray short line beside the empty state.
                  if (providers.isNotEmpty)
                    Container(
                      width: 200,
                      decoration: BoxDecoration(
                        border: BorderDirectional(
                          end: BorderSide(color: c.border),
                        ),
                      ),
                      child: _navRail(providers, sel),
                    ),
                  Expanded(child: pane),
                ],
              );
            },
          ),
        ),
      ],
    );
  }

  Widget _providerAvatar(ProviderItem p, bool selected) {
    final c = context.colors;
    return Container(
      width: 40,
      height: 40,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: selected ? c.selected : c.surface,
        border: Border.all(
          color: selected
              ? c.foregroundSubtle.withValues(alpha: 0.5)
              : c.border.withValues(alpha: 0.6),
        ),
      ),
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Text(
            _initials(p.name),
            style: context.typography.base.copyWith(
              color: c.foreground,
              fontWeight: FontWeight.w600,
            ),
          ),
          Positioned(
            bottom: -1,
            right: -1,
            child: SettingsStatusDot(
              tone: switch (p.status) {
                ProviderStatus.connected => SettingsTone.green,
                ProviderStatus.error => SettingsTone.red,
                ProviderStatus.notConfigured => SettingsTone.subtle,
              },
            ),
          ),
        ],
      ),
    );
  }

  /// The provider rail at md and up (reference: grid-cols-[56px_minmax(0,1fr)]
  /// on mobile, where we run the list along the top instead - see _navStrip).
  /// Built-in providers form the reference's preset group; custom providers are
  /// drag-sortable.
  Widget _navRail(List<ProviderItem> providers, ProviderItem? sel) {
    final c = context.colors;
    final preset = providers.where((p) => p.builtIn).toList();
    final custom = providers.where((p) => !p.builtIn).toList();

    Widget tile(ProviderItem p) {
      final selected = p.id == sel?.id && !_picker;
      final content = Container(
        constraints: const BoxConstraints(
          minHeight: ReevSpacing.minTouchTarget,
        ),
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 8,
          vertical: 4,
        ),
        decoration: BoxDecoration(
          color: selected ? c.selected : null,
          borderRadius: BorderRadius.circular(10),
        ),
        child: Row(
          children: [
            _providerAvatar(p, selected),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                p.name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: context.typography.base.copyWith(
                  color: c.foreground,
                  fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                ),
              ),
            ),
          ],
        ),
      );
      return Semantics(
        button: true,
        selected: selected,
        label: p.name,
        child: InkWell(
          borderRadius: BorderRadius.circular(10),
          onTap: () => setState(() {
            _selected = p.id;
            _picker = false;
          }),
          child: content,
        ),
      );
    }

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 8),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final p in preset) tile(p),
          if (preset.isNotEmpty && custom.isNotEmpty)
            Divider(height: 12, color: c.border),
          _ReorderColumn(
            itemCount: custom.length,
            itemKey: (i) => custom[i].id,
            itemBuilder: (i) => tile(custom[i]),
            feedbackWidth: 40,
            onReorder: (oldIndex, newIndex) {
              final ids = [for (final p in custom) p.id];
              final moved = ids.removeAt(oldIndex);
              ids.insert(newIndex > oldIndex ? newIndex - 1 : newIndex, moved);
              _c.update((s) {
                final byId = {for (final p in s.providers) p.id: p};
                s.providers = [
                  for (final p in preset) p,
                  for (final id in ids) byId[id]!,
                ];
              });
            },
          ),
        ],
      ),
    );
  }

  /// The provider list along the top, for the widths where the rail would eat
  /// the detail's width. Same items, same selection, same drag-reorder for the
  /// providers the user added - laid out across the screen instead of down it.
  Widget _navStrip(List<ProviderItem> providers, ProviderItem? sel) {
    final c = context.colors;
    final t = context.typography;
    final preset = providers.where((p) => p.builtIn).toList();
    final custom = providers.where((p) => !p.builtIn).toList();

    Widget chip(ProviderItem p) {
      final selected = p.id == sel?.id && !_picker;
      return Semantics(
        button: true,
        selected: selected,
        label: p.name,
        child: InkWell(
          borderRadius: BorderRadius.circular(22),
          onTap: () => setState(() {
            _selected = p.id;
            _picker = false;
          }),
          child: Container(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
              maxWidth: 180,
            ),
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: 8,
              vertical: 4,
            ),
            decoration: BoxDecoration(
              color: selected ? c.selected : null,
              borderRadius: BorderRadius.circular(22),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                _providerAvatar(p, selected),
                const SizedBox(width: 8),
                Flexible(
                  child: Text(
                    p.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.base.copyWith(
                      color: c.foreground,
                      fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      );
    }

    return Container(
      decoration: BoxDecoration(
        border: BorderDirectional(bottom: BorderSide(color: c.border)),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
        child: Row(
          children: [
            for (final p in preset) chip(p),
            if (preset.isNotEmpty && custom.isNotEmpty)
              Container(
                width: 1,
                height: 32,
                margin: const EdgeInsets.symmetric(horizontal: 6),
                color: c.border,
              ),
            if (custom.isNotEmpty)
              _ReorderColumn(
                axis: Axis.horizontal,
                itemCount: custom.length,
                itemKey: (i) => custom[i].id,
                itemBuilder: (i) => chip(custom[i]),
                feedbackWidth: 140,
                feedbackText: (i) => custom[i].name,
                onReorder: (oldIndex, newIndex) {
                  final ids = [for (final p in custom) p.id];
                  final moved = ids.removeAt(oldIndex);
                  ids.insert(
                    newIndex > oldIndex ? newIndex - 1 : newIndex,
                    moved,
                  );
                  _c.update((s) {
                    final byId = {for (final p in s.providers) p.id: p};
                    s.providers = [
                      for (final p in preset) p,
                      for (final id in ids) byId[id]!,
                    ];
                  });
                },
              ),
          ],
        ),
      ),
    );
  }

  Widget _detail(ProviderItem sel) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final editable = !sel.builtIn;
    final template = _templateFor(sel);

    final account = sel.account;
    if (account != null) return _accountDetail(sel, account);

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
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.lg.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              if (sel.builtIn)
                Padding(
                  padding: const EdgeInsetsDirectional.only(end: 8),
                  child: SettingsBadge(l.settingsPluginPluginsBuiltIn),
                ),
              Switch(
                value: sel.enabled,
                onChanged: _busy
                    ? null
                    : (v) => _run(
                        _c.onProviderSetEnabled == null
                            ? null
                            : () => _c.onProviderSetEnabled!(sel.id, v),
                        () => _mutateProvider(
                          sel.id,
                          (p) => p.copyWith(enabled: v),
                        ),
                      ),
              ),
            ],
          ),
          if (!sel.enabled)
            Text(
              l.settingsModelProviderDisabledStatus,
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
          const SizedBox(height: 16),
          _fieldLabel(l.settingsModelProviderName),
          SettingsTextField(
            controller: _name,
            hint: l.settingsModelProviderNamePlaceholder,
            onChanged: editable ? (_) {} : null,
          ),
          const SizedBox(height: 12),
          _fieldLabel(l.settingsModelProviderBaseUrl),
          SettingsTextField(
            controller: _url,
            hint: l.settingsModelProviderBaseUrlPlaceholder,
            // Repaint per keystroke: the hint below reads the text.
            onChanged: editable ? (_) => setState(() {}) : null,
          ),
          if (_urlInvalid)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                l.settingsModelProviderBaseUrlInvalid,
                key: const ValueKey('provider-base-url-invalid'),
                style: t.sm.copyWith(color: c.destructive),
              ),
            ),
          const SizedBox(height: 12),
          _fieldLabel(l.settingsModelProviderApiFormat),
          _FormatPicker(
            value: _format,
            // Unsupported stored type: shown and locked, so a save cannot
            // silently change how the provider talks to its host.
            onChanged: editable && _formats.containsKey(_format)
                ? (v) => setState(() => _format = v)
                : null,
          ),
          if (_format == 'google-liveapi') ...[
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      _fieldLabel(l.settingsModelProviderAudioTranscription),
                      Text(
                        l.settingsModelProviderAudioTranscriptionHint,
                        style: t.sm.copyWith(color: c.foregroundSubtle),
                      ),
                    ],
                  ),
                ),
                Switch(
                  key: const ValueKey('audio-transcription'),
                  value: _audio,
                  onChanged: editable ? (v) => setState(() => _audio = v) : null,
                ),
              ],
            ),
          ],
          const SizedBox(height: 12),
          _fieldLabel(l.settingsModelProviderApiKey),
          Stack(
            alignment: AlignmentDirectional.centerEnd,
            children: [
              ReevTextField(
                controller: _key,
                hint: sel.apiKeySet
                    ? '••••••••••••'
                    : l.settingsModelProviderApiKeyPlaceholder,
                obscureText: !_keyVisible,
                mobileInputSafe: false,
              ),
              IconButton(
                icon: Icon(
                  _keyVisible ? Icons.visibility_off : Icons.visibility,
                  size: 18,
                  color: c.foregroundSubtle,
                ),
                onPressed: () => setState(() => _keyVisible = !_keyVisible),
              ),
            ],
          ),
          if (!sel.apiKeySet)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                l.settingsModelProviderApiKeyDisabledHint,
                style: t.sm.copyWith(color: c.foregroundSubtle),
              ),
            ),
          if (template != null &&
              template.apiKeyUrl.isNotEmpty &&
              _c.onLaunchUrl != null)
            Align(
              alignment: AlignmentDirectional.centerStart,
              child: TextButton.icon(
                onPressed: () => _c.onLaunchUrl!(template.apiKeyUrl),
                icon: Icon(Icons.open_in_new, size: 15, color: c.primary),
                label: Text(
                  l.settingsModelProviderGetApiKey,
                  style: t.sm.copyWith(color: c.primary),
                ),
              ),
            ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              SettingsPillButton(
                label: l.settingsModelProviderSave,
                primary: true,
                onPressed: !editable || _busy ? null : () => _save(sel),
              ),
              SettingsPillButton(
                label: _connTesting
                    ? l.settingsModelProviderTestConnectionRunning
                    : l.settingsModelProviderTestConnection,
                icon: Icons.wifi_tethering,
                onPressed: _busy || _connTesting
                    ? null
                    : () => _testConnection(sel),
              ),
              SettingsPillButton(
                label: l.settingsModelProviderDiscover,
                icon: Icons.travel_explore,
                onPressed: _busy ? null : () => _discover(sel),
              ),
              if (editable && sel.apiKeySet && _c.onProviderRemoveKey != null)
                SettingsPillButton(
                  label: l.settingsModelProviderRemoveKey,
                  icon: Icons.key_off,
                  destructive: true,
                  onPressed: _busy || _connTesting ? null : () => _removeKey(sel),
                ),
              if (editable)
                SettingsPillButton(
                  label: l.settingsModelProviderDelete,
                  onPressed: _busy ? null : () => _delete(sel),
                ),
            ],
          ),
          if (_connFeedback != null) ...[
            const SizedBox(height: 8),
            Text(
              _connFeedback!,
              key: const ValueKey('provider-connection-feedback'),
              style: t.sm.copyWith(color: _connOk ? c.success : c.destructive),
            ),
          ],
          if (_error != null) ...[
            const SizedBox(height: 8),
            Text(_error!, style: t.sm.copyWith(color: c.destructive)),
          ],
          const SizedBox(height: 16),
          Divider(height: 1, color: c.border),
          const SizedBox(height: 12),
          _modelsSection(sel),
        ],
      ),
    );
  }

  /// Detail pane for a subscription-account provider: who is signed in, the
  /// plan and usage the host reports, and the models this account can use.
  /// There is no base URL, key or API format to edit; those come from the
  /// host's sign-in, not from this screen.
  Widget _accountDetail(ProviderItem sel, ProviderAccount account) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;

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
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.lg.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              Switch(
                value: sel.enabled,
                onChanged: _busy
                    ? null
                    : (v) => _run(
                        _c.onProviderSetEnabled == null
                            ? null
                            : () => _c.onProviderSetEnabled!(sel.id, v),
                        () => _mutateProvider(
                          sel.id,
                          (p) => p.copyWith(enabled: v),
                        ),
                      ),
              ),
            ],
          ),
          if (!sel.enabled)
            Text(
              l.settingsModelProviderDisabledStatus,
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
          const SizedBox(height: 16),
          _accountCard(account),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              // With no models the empty state below owns the action, so the
              // same button is not shown twice.
              if (_c.onModelsDiscover != null && sel.models.isNotEmpty)
                SettingsPillButton(
                  label: l.settingsModelProviderDiscover,
                  icon: Icons.travel_explore,
                  onPressed: _busy ? null : () => _discover(sel),
                ),
            ],
          ),
          if (_error != null) ...[
            const SizedBox(height: 8),
            Text(_error!, style: t.sm.copyWith(color: c.destructive)),
          ],
          const SizedBox(height: 16),
          Divider(height: 1, color: c.border),
          const SizedBox(height: 12),
          if (sel.models.isEmpty)
            _accountModelsEmpty(sel)
          else
            _modelsSection(sel),
        ],
      ),
    );
  }

  /// Signed-in line, plan, the usage windows the host reports, and Sign out.
  /// Every number comes from the host; a window it did not send renders
  /// nothing, and no usage read yet says so instead of showing a zero.
  Widget _accountCard(ProviderAccount a) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                color: a.signedIn ? c.success : c.foregroundSubtle,
                shape: BoxShape.circle,
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                a.email.isEmpty
                    ? l.settingsModelProviderAccountSignedIn
                    : l.settingsModelProviderAccountSignedInAs(a.email),
                key: const ValueKey('account-signed-in'),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: t.base.copyWith(color: c.foreground),
              ),
            ),
            if (a.plan != null) ...[
              const SizedBox(width: 8),
              SettingsBadge(a.plan!),
            ],
          ],
        ),
        if (!a.usageLoaded)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Text(
              l.settingsModelProviderAccountUsageNotLoaded,
              key: const ValueKey('account-usage-not-loaded'),
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
          )
        else ...[
          if (a.session != null)
            _accountUsageLine(
              l.settingsModelProviderAccountUsageSession,
              l.settingsModelProviderAccountUsageSessionLimit,
              a.session!,
              'account-usage-session',
            ),
          if (a.weekly != null)
            _accountUsageLine(
              l.settingsModelProviderAccountUsageWeekly,
              l.settingsModelProviderAccountUsageWeeklyLimit,
              a.weekly!,
              'account-usage-weekly',
            ),
          // How old the numbers are. The read is a snapshot, and without this
          // a percentage from an hour ago reads exactly like one from a minute
          // ago. No time on the read means no line, rather than a guessed age.
          if (a.fetchedAt != null)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                l.settingsModelProviderAccountUsageAge(
                  _ageOf(a.fetchedAt!, DateTime.now(), l),
                ),
                key: const ValueKey('account-usage-age'),
                style: t.sm.copyWith(color: c.foregroundSubtle),
              ),
            ),
        ],
        if (_c.onAccountSignOut != null) ...[
          const SizedBox(height: 12),
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: SettingsPillButton(
              label: l.settingsModelProviderAccountSignOut,
              destructive: true,
              onPressed: _busy ? null : _signOutAccount,
            ),
          ),
        ],
      ],
    );
  }

  /// One usage window: "<label>  ·  Resets in 2d 3h". The numbers are always shown, because
  /// they are what tells a user how much is left. A window reads as reached only when both
  /// hold: it has nothing left (0, or the reference's 5% depleted threshold) and its reset is
  /// still ahead. A window with no reset time never gets the reached label - nothing says the
  /// window is still the current one - and a window whose reset has passed is the next window,
  /// so it shows its numbers instead of a sentence about a limit that already lifted.
  Widget _accountUsageLine(
    String Function(String percent) label,
    String limitLabel,
    ProviderUsageWindow w,
    String keyName,
  ) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final pct = w.remainingPercent == w.remainingPercent.roundToDouble()
        ? '${w.remainingPercent.round()}'
        : w.remainingPercent.toStringAsFixed(1);
    final at = w.resetAt;
    final now = DateTime.now();
    final local = at?.toLocal();
    final reached =
        w.remainingPercent <= 5 && local != null && local.isAfter(now);
    final left = local == null ? '' : _resetsIn(local, now, l);
    final head = reached ? limitLabel : label(pct);
    final text = left.isEmpty
        ? head
        : '$head  ·  ${l.settingsModelProviderAccountResetsIn(left)}';
    return Padding(
      padding: const EdgeInsets.only(top: 4),
      child: Text(
        text,
        key: ValueKey(keyName),
        style: t.sm.copyWith(
          color: reached ? c.destructive : c.foregroundSubtle,
        ),
      ),
    );
  }

  /// "2d", "2d 3h", "2h", "2h 10m", "5m" since the read; the unit travels
  /// inside the token, a zero remainder is left off ("2h", not "2h 0m"), and a
  /// read under a minute old still counts as "1m" so the line never says
  /// "Updated 0m ago".
  static String _ageOf(DateTime at, DateTime now, ReevL10n l) {
    final d = now.difference(at);
    if (d.isNegative) return l.commonDurationMinutes(1);
    final days = d.inDays, hours = d.inHours % 24, mins = d.inMinutes % 60;
    if (days > 0) {
      return hours == 0
          ? l.commonDurationDays(days)
          : '${l.commonDurationDays(days)} ${l.commonDurationHours(hours)}';
    }
    if (d.inHours > 0) {
      return mins == 0
          ? l.commonDurationHours(d.inHours)
          : '${l.commonDurationHours(d.inHours)} ${l.commonDurationMinutes(mins)}';
    }
    return l.commonDurationMinutes(d.inMinutes < 1 ? 1 : d.inMinutes);
  }

  /// "2d 3h", "5h 10m", "12m"; empty once the time has passed.
  static String _resetsIn(DateTime at, DateTime now, ReevL10n l) {
    final d = at.difference(now);
    if (d.isNegative || d == Duration.zero) return '';
    final days = d.inDays, hours = d.inHours % 24, mins = d.inMinutes % 60;
    if (days > 0) {
      return '${l.commonDurationDays(days)} ${l.commonDurationHours(hours)}';
    }
    if (d.inHours > 0) {
      return '${l.commonDurationHours(d.inHours)} '
          '${l.commonDurationMinutes(mins)}';
    }
    return l.commonDurationMinutes(d.inMinutes < 1 ? 1 : d.inMinutes);
  }

  Future<void> _signOutAccount() async {
    final hook = _c.onAccountSignOut;
    if (hook == null) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    String? err;
    try {
      err = await hook();
    } catch (e) {
      err = '$e'.replaceFirst('Exception: ', '');
    }
    if (!mounted) return;
    setState(() {
      _busy = false;
      _error = err;
    });
  }

  /// No models on an account row. Says what actually happened instead of a
  /// generic "no models": discovery has not run, it ran and failed, or it ran
  /// and found none. A failure shows the catalog line for the host's code, one
  /// line, never the host's own message; the full text is in the Discover
  /// sheet, which shows it on a retry.
  Widget _accountModelsEmpty(ProviderItem sel) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final disc = sel.discovery;
    final canRun = _c.onModelsDiscover != null;

    final String message;
    final bool failed;
    if (disc == null) {
      message = l.settingsModelProviderAccountNoModelsYet;
      failed = false;
    } else if (disc.failed && disc.code != 'empty_catalog') {
      message = _discoveryFailureText(disc.code);
      failed = true;
    } else {
      message = l.settingsModelProviderDiscoveryNoneFound;
      failed = false;
    }

    return Container(
      key: const ValueKey('account-models-empty'),
      padding: const EdgeInsetsDirectional.all(16),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: failed ? c.destructive : c.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(
                failed ? Icons.error_outline : Icons.info_outline,
                size: 16,
                color: failed ? c.destructive : c.foregroundSubtle,
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  message,
                  key: const ValueKey('account-models-empty-text'),
                  style: t.base.copyWith(
                    color: failed ? c.destructive : c.foregroundSubtle,
                  ),
                ),
              ),
            ],
          ),
          if (canRun) ...[
            const SizedBox(height: 8),
            SettingsPillButton(
              key: const ValueKey('account-models-action'),
              label: disc == null
                  ? l.settingsModelProviderDiscover
                  : l.settingsModelProviderRetry,
              icon: Icons.travel_explore,
              onPressed: _busy ? null : () => _discover(sel),
            ),
          ],
        ],
      ),
    );
  }

  /// Host discovery code -> catalog line. A code we do not know falls back to
  /// a generic line; the retry is the way to the host's own text.
  String _discoveryFailureText(String code) {
    final l = widget.scope.l;
    switch (code) {
      case 'not_signed_in':
        return l.settingsModelProviderDiscoveryNotSignedIn;
      case 'network':
        return l.settingsModelProviderDiscoveryNetwork;
      case 'not_json':
        return l.settingsModelProviderDiscoveryNotJson;
    }
    if (code.startsWith('http_')) {
      return l.settingsModelProviderDiscoveryHttp(
        code.substring('http_'.length),
      );
    }
    return l.settingsModelProviderAccountDiscoveryFailed;
  }

  ProviderTemplateItem? _templateFor(ProviderItem p) {
    final all = _c.providerTemplates ?? providerTemplateCatalog;
    // Same api type first: Gemini REST and Gemini Live share a host.
    final catalog = [
      ...all.where((x) => x.apiFormat == p.apiFormat),
      ...all.where((x) => x.apiFormat != p.apiFormat),
    ];
    for (final tpl in catalog) {
      if (p.baseUrl.isNotEmpty && p.baseUrl.startsWith(tpl.baseUrl)) {
        return tpl;
      }
      if (tpl.baseUrl.isNotEmpty && tpl.baseUrl.startsWith(p.baseUrl)) {
        return tpl;
      }
    }
    return null;
  }

  Widget _fieldLabel(String text) => Padding(
    padding: const EdgeInsets.only(bottom: 4),
    child: Text(
      text,
      style: context.typography.base.copyWith(
        color: context.colors.foregroundSubtle,
      ),
    ),
  );

  Future<void> _save(ProviderItem sel) async {
    // Same normalisation the reference applies before writing (trim, drop
    // trailing slashes, collapse a doubled scheme://host). The value is not
    // rejected here: the host stays the authority on what a URL may be.
    final normalizedUrl = _normalizeBaseUrl(_url.text);
    if (normalizedUrl != _url.text) {
      setState(() => _url.text = normalizedUrl);
    }
    await _run(
      _c.onProviderSave == null
          ? null
          : () => _c.onProviderSave!(
              sel.id,
              ProviderDraft(
                name: _name.text.trim().isEmpty ? sel.name : _name.text.trim(),
                baseUrl: normalizedUrl,
                apiKey: _key.text,
                apiFormat: _format,
                audioTranscription: _audio,
              ),
            ),
      () => _mutateProvider(
        sel.id,
        (p) => p.copyWith(
          name: _name.text.trim().isEmpty ? p.name : _name.text.trim(),
          baseUrl: _url.text.trim(),
          apiFormat: _format,
          audioTranscription: _audio,
          apiKeySet: p.apiKeySet || _key.text.isNotEmpty,
        ),
      ),
    );
  }

  Future<void> _delete(ProviderItem sel) async {
    await _run(
      _c.onProviderDelete == null ? null : () => _c.onProviderDelete!(sel.id),
      () => _c.update(
        (s) => s.providers = [
          for (final p in s.providers)
            if (p.id != sel.id) p,
        ],
      ),
    );
    if (mounted) {
      setState(() {
        _loaded = null;
        _selected = null;
      });
    }
  }

  Widget _modelsSection(ProviderItem sel) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                l.settingsModelProviderModels,
                style: t.base.copyWith(color: c.foregroundSubtle),
              ),
            ),
            SettingsPillButton(
              label: l.settingsModelProviderAddModel,
              icon: Icons.add,
              onPressed: _busy ? null : () => _editModel(sel, null),
            ),
          ],
        ),
        const SizedBox(height: 8),
        if (sel.models.isEmpty)
          Container(
            height: 48,
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: c.border),
            ),
            child: Row(
              children: [
                Icon(Icons.info_outline, size: 16, color: c.foregroundSubtle),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    l.settingsModelProviderModelsEmpty,
                    style: t.base.copyWith(color: c.foregroundSubtle),
                  ),
                ),
              ],
            ),
          )
        else
          Container(
            decoration: BoxDecoration(
              color: c.surface,
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: c.border),
            ),
            clipBehavior: Clip.antiAlias,
            child: _ReorderColumn(
              itemCount: sel.models.length,
              itemKey: (i) => sel.models[i],
              itemBuilder: (i) => _modelRow(sel, sel.models[i]),
              feedbackWidth: 280,
              feedbackText: (i) =>
                  sel.modelLabels[sel.models[i]] ?? sel.models[i],
              onReorder: (oldIndex, newIndex) {
                final ids = [...sel.models];
                final moved = ids.removeAt(oldIndex);
                ids.insert(
                  newIndex > oldIndex ? newIndex - 1 : newIndex,
                  moved,
                );
                _run(
                  _c.onModelReorder == null
                      ? null
                      : () => _c.onModelReorder!(sel.id, ids),
                  () => _mutateProvider(sel.id, (p) => p.copyWithModels(ids)),
                );
              },
            ),
          ),
        if (_testFeedback != null)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(
              _testFeedback!,
              style: t.sm.copyWith(color: _testOk ? c.success : c.destructive),
            ),
          ),
      ],
    );
  }

  Widget _modelRow(ProviderItem sel, String modelId) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final meta = sel.metaFor(modelId);
    final label = sel.modelLabels[modelId] ?? '';
    final testing = _testing.contains(modelId);
    // Reference ProviderFormControls.tsx:245-249 @82a618d4 (spec 28.6, D18.6): at <=767px
    // four action controls fill the row and the name column is left with about
    // 16px, so the name takes the first line alone and the actions move to a
    // second line, end-aligned. At md and up the row is the single flex it
    // always was, so desktop geometry does not move.
    final narrow = MediaQuery.sizeOf(context).width < 768;
    // What the model declares it can take, on its own row. The reference draws
    // both badges together (ProviderFormControls.tsx:262-285 @82a618d4) and its vision
    // badge is ModelInputCapabilityBadge: a pill that follows the input format
    // the hub parsed into inputModalities. The reference hides that badge for
    // glm-5.3 on a zhipu coding-plan account; we do not model that access kind,
    // so the badge follows the capability fact alone. They stay under the name
    // at every width: the reference hides them below md (`max-md:hidden`)
    // because its name shares the line with them, and ours does not, so on a
    // phone they sit on their own line under a name that now has the full row.
    final badges = <Widget>[
      if (meta.contextWindow != null)
        FittedBox(
          fit: BoxFit.scaleDown,
          alignment: AlignmentDirectional.centerStart,
          child: SettingsBadge(
            l.settingsModelProviderContextWindowBadgeLabel(
              '${meta.contextWindow}',
            ),
          ),
        ),
      if (meta.inputModalities.contains('image'))
        _VisionBadge(l.modelCapabilityVision),
    ];
    final name = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          label.isNotEmpty ? label : modelId,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: t.base.copyWith(
            color: meta.enabled ? c.foreground : c.foregroundSubtle,
          ),
        ),
        if (label.isNotEmpty)
          Text(
            modelId,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: t.sm.copyWith(
              color: c.foregroundSubtle,
              fontFamily: 'monospace',
            ),
          ),
        if (badges.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Wrap(
              spacing: 6,
              runSpacing: 4,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: badges,
            ),
          ),
      ],
    );
    final actions = <Widget>[
      if (testing)
        const SizedBox(
          width: 18,
          height: 18,
          child: CircularProgressIndicator(strokeWidth: 2),
        )
      else ...[
        IconButton(
          visualDensity: VisualDensity.compact,
          tooltip: l.settingsModelProviderTestModel,
          icon: Icon(Icons.speed, size: 18, color: c.foregroundSubtle),
          onPressed: _busy ? null : () => _test(sel, modelId),
        ),
        IconButton(
          visualDensity: VisualDensity.compact,
          tooltip: l.settingsModelProviderEditModel,
          icon: Icon(Icons.tune, size: 18, color: c.foregroundSubtle),
          onPressed: _busy ? null : () => _editModel(sel, modelId),
        ),
        IconButton(
          visualDensity: VisualDensity.compact,
          tooltip: l.settingsModelProviderDelete,
          icon: Icon(Icons.delete_outline, size: 18, color: c.foregroundSubtle),
          onPressed: _busy ? null : () => _deleteModel(sel, modelId),
        ),
      ],
      Switch(
        value: meta.enabled,
        onChanged: _busy
            ? null
            : (v) => _run(
                _c.onModelSetEnabled == null
                    ? null
                    : () => _c.onModelSetEnabled!(sel.id, modelId, v),
                () => _mutateProvider(
                  sel.id,
                  (p) => p.copyWith(
                    modelMeta: {
                      ...p.modelMeta,
                      modelId: meta.copyWith(enabled: v),
                    },
                  ),
                ),
              ),
      ),
    ];

    return Container(
      constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 12,
        vertical: 8,
      ),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: c.border, width: 0.5)),
      ),
      child: narrow
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                name,
                const SizedBox(height: 4),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: actions,
                ),
              ],
            )
          : Row(
              children: [
                Expanded(child: name),
                ...actions,
              ],
            ),
    );
  }

  Future<void> _test(ProviderItem sel, String modelId) async {
    final l = widget.scope.l;
    final hook = _c.onModelTest;
    setState(() => _testing.add(modelId));
    final String? err;
    if (hook == null) {
      err = l.settingsModelProviderTestModelProviderUnavailable;
    } else {
      err = await hook(sel.id, modelId);
    }
    if (!mounted) return;
    setState(() {
      _testing.remove(modelId);
      _testOk = err == null;
      _testFeedback = err == null
          ? l.settingsModelProviderTestModelSuccessWithIdentity(
              sel.name,
              modelId,
            )
          : l.settingsModelProviderTestModelFailedWithIdentity(
              sel.name,
              modelId,
              err,
            );
    });
  }

  Future<void> _deleteModel(ProviderItem sel, String modelId) async {
    await _run(
      _c.onModelDelete == null
          ? null
          : () => _c.onModelDelete!(sel.id, modelId),
      () => _mutateProvider(
        sel.id,
        (p) => p.copyWithModels([
          for (final m in p.models)
            if (m != modelId) m,
        ]),
      ),
    );
  }

  Future<void> _editModel(ProviderItem sel, String? modelId) async {
    final l = widget.scope.l;
    final result = await showModalBottomSheet<_ModelDraft>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      // A stray tap on the barrier used to close the sheet with a null result:
      // no write, no message, indistinguishable from a save. The editor now
      // closes only through Cancel, a successful Save, or a drag down.
      isDismissible: false,
      builder: (_) => _ModelEditorSheet(
        l: l,
        providerId: sel.id,
        resolve: _c.onModelResolveConfig,
        existing: modelId,
        initialLabel: modelId == null ? '' : (sel.modelLabels[modelId] ?? ''),
        initialMeta: modelId == null
            ? const ProviderModelMeta()
            : sel.metaFor(modelId),
      ),
    );
    if (result == null || !mounted) return;
    if (modelId == null) {
      await _run(
        _c.onModelAdd == null
            ? null
            : () async {
                final err = await _c.onModelAdd!(sel.id, result.id);
                if (err != null) return err;
                // An add writes the editor's values whole. The partial patch
                // is the edit path's shape: it exists so a field he never
                // touched keeps following the recommendation instead of being
                // frozen by the save, and on an add there is no earlier row to
                // leave alone. Taking it here meant the write after the add
                // never happened at all - the patch is always non-null, so the
                // return below was unreachable.
                return _c.onModelMetaSave?.call(sel.id, result.id, result.meta);
              },
        () => _mutateProvider(
          sel.id,
          (p) => p.copyWithModels([...p.models, result.id]).copyWith(
            modelMeta: {...p.modelMeta, result.id: result.meta},
            modelLabels: {
              ...p.modelLabels,
              if (result.label.isNotEmpty) result.id: result.label,
            },
          ),
        ),
      );
    } else {
      await _run(
        result.patch != null && _c.onModelConfigPatch != null
            ? () => _c.onModelConfigPatch!(sel.id, modelId, result.patch!)
            : _c.onModelMetaSave == null
            ? null
            : () => _c.onModelMetaSave!(sel.id, modelId, result.meta),
        () => _mutateProvider(
          sel.id,
          (p) => p.copyWith(
            modelMeta: {...p.modelMeta, modelId: result.meta},
            modelLabels: {
              ...p.modelLabels,
              if (result.label.isNotEmpty) modelId: result.label,
            }..removeWhere((k, _) => result.label.isEmpty && k == modelId),
          ),
        ),
      );
      if (result.label != (sel.modelLabels[modelId] ?? '') &&
          _c.onModelLabel != null) {
        await _c.onModelLabel!(sel.id, modelId, result.label);
      }
    }
  }

  /// Reference: settings/model-provider-section/ProviderDraftSave.ts:14-34 @82a618d4.
  static String _normalizeBaseUrl(String raw) {
    final normalized = raw.trim().replaceAll(RegExp(r'/+$'), '');
    if (normalized.isEmpty) return '';
    final parsed = Uri.tryParse(normalized);
    if (parsed == null || !(parsed.isScheme('http') || parsed.isScheme('https'))) {
      return normalized;
    }
    final marker = '${parsed.scheme}://${parsed.host}';
    final duplicateIndex = normalized.indexOf(marker, marker.length);
    if (duplicateIndex < 0) return normalized;
    String trimSlashes(String v) => v.replaceAll(RegExp(r'/+$'), '');
    final first = trimSlashes(normalized.substring(0, duplicateIndex));
    final second = trimSlashes(normalized.substring(duplicateIndex));
    return first == second ? first : normalized;
  }

  /// Inline hint while typing: a value that is not a full http(s) URL. Empty
  /// is fine (the provider may inherit an endpoint), so it never flags.
  bool get _urlInvalid {
    final raw = _url.text.trim();
    if (raw.isEmpty) return false;
    final parsed = Uri.tryParse(raw);
    return !(parsed != null &&
        (parsed.isScheme('http') || parsed.isScheme('https')) &&
        parsed.host.isNotEmpty);
  }

  /// Provider-level connection test. Reuses the discovery path with the values
  /// in the fields, so it works before any model exists and never needs the
  /// stored key: a provider that answers with a model list is connected.
  Future<void> _testConnection(ProviderItem sel) async {
    final l = widget.scope.l;
    final draftHook = _c.onModelsDiscoverDraft;
    final storedHook = _c.onModelsDiscover;
    setState(() {
      _connTesting = true;
      _connFeedback = null;
    });
    String? err;
    if (draftHook == null && storedHook == null) {
      err = l.settingsModelProviderTestModelProviderUnavailable;
    } else {
      try {
        final list = draftHook != null
            ? await draftHook(
                sel.id,
                ProviderDraft(
                  name: _name.text.trim(),
                  baseUrl: _normalizeBaseUrl(_url.text),
                  apiKey: _key.text,
                  apiFormat: _format,
                ),
              )
            : await storedHook!(sel.id);
        if (list == null) {
          err = l.settingsModelProviderTestModelProviderUnavailable;
        } else if (list.isEmpty) {
          err = l.settingsModelProviderTestModelErrorModelNotFound;
        }
      } catch (e) {
        err = e.toString().replaceFirst('Exception: ', '');
      }
    }
    if (!mounted) return;
    setState(() {
      _connTesting = false;
      _connOk = err == null;
      _connFeedback = err == null
          ? l.settingsModelProviderTestConnectionSuccess(sel.name)
          : l.settingsModelProviderTestConnectionFailed(sel.name, err);
    });
  }

  /// Drop the stored key. The host treats an explicit empty apiKey as the
  /// clear signal, so this is not the same as saving with the field blank.
  Future<void> _removeKey(ProviderItem sel) async {
    final hook = _c.onProviderRemoveKey;
    if (hook == null) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    final err = await hook(
      sel.id,
      ProviderDraft(
        name: _name.text.trim().isEmpty ? sel.name : _name.text.trim(),
        baseUrl: _normalizeBaseUrl(_url.text),
        apiFormat: _format,
        audioTranscription: _audio,
      ),
    );
    if (!mounted) return;
    setState(() {
      _busy = false;
      _error = err;
      if (err == null) {
        _key.clear();
        _keyVisible = false;
      }
    });
    if (err == null) {
      _mutateProvider(sel.id, (p) => p.copyWith(apiKeySet: false));
    }
  }

  Future<void> _discover(ProviderItem sel) async {
    final l = widget.scope.l;
    final added = await showModalBottomSheet<List<DiscoveredModelItem>>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (_) => _DiscoverSheet(
        l: l,
        providerName: sel.name,
        // Same test as the models list (hub testModelConnectivity), so the
        // result line is the same one. A failure shows the hub's own error;
        // nothing is faked and nothing is added or saved by testing.
        // Prefer the draft hook: tests what is on screen (typed key and base
        // URL), the same values Discover just used. An account row has no
        // fields on screen, so it uses the provider-only hooks; a draft there
        // would send an empty base URL and key.
        test: sel.account != null
            ? (_c.onModelTest == null
                  ? null
                  : (modelId) => _c.onModelTest!(sel.id, modelId))
            : _c.onModelTestDraft != null
            ? (modelId) => _c.onModelTestDraft!(
                sel.id,
                modelId,
                ProviderDraft(
                  name: _name.text.trim(),
                  baseUrl: _url.text.trim(),
                  apiKey: _key.text,
                  apiFormat: _format,
                ),
              )
            : _c.onModelTest == null
            ? null
            : (modelId) => _c.onModelTest!(sel.id, modelId),
        fetch: sel.account != null
            ? (_c.onModelsDiscover == null
                  ? null
                  : () => _c.onModelsDiscover!(sel.id))
            : _c.onModelsDiscoverDraft != null
            ? () => _c.onModelsDiscoverDraft!(
                sel.id,
                ProviderDraft(
                  name: _name.text.trim(),
                  baseUrl: _url.text.trim(),
                  apiKey: _key.text,
                  apiFormat: _format,
                ),
              )
            : _c.onModelsDiscover == null
            ? null
            : () => _c.onModelsDiscover!(sel.id),
      ),
    );
    // The host records the discovery outcome on the provider rule
    // (`config.discovery`), so the view is pulled again after the sheet closes;
    // that is what replaces "not run yet" with the real result. It happens for
    // a URL-and-key row too: the composer's picker reads a different host view
    // from this list, so a discovered model reaches it only if both catalogs
    // are refreshed, and a row without an account is exactly the one that used
    // to skip this call.
    final refresh = _c.onProvidersRefresh;
    if (refresh != null) await refresh();
    if (!mounted) return;
    if (added == null || added.isEmpty || !mounted) return;
    for (final m in added) {
      if (sel.models.contains(m.id)) continue;
      // Store the metadata the hub was handed, and only that: a field the
      // provider did not return keeps ProviderModelMeta's own default rather
      // than a value we invent (reference: ProviderModelDiscoveryDialog.tsx:
      // 151-174, conditional spreads).
      var meta = ProviderModelMeta(
        contextWindow: m.contextWindow,
        maxOutputTokens: m.maxOutputTokens,
      );
      if (m.inputModalities.isNotEmpty) {
        meta = meta.copyWith(inputModalities: m.inputModalities.toSet());
      }
      // The hub only learns what discovery returned: a partial patch with
      // just those keys, so inherited values the row did not carry stay.
      // Output modalities are not stored: ProviderModelMeta has no field for
      // them (reference discovery writes them; a separate change).
      final patch = <String, Object?>{
        if (m.contextWindow != null) 'contextWindow': m.contextWindow,
        if (m.maxOutputTokens != null) 'maxOutputTokens': m.maxOutputTokens,
        if (m.inputModalities.isNotEmpty)
          'inputModalities': m.inputModalities.toSet().toList()..sort(),
      };
      await _run(
        _c.onModelAdd == null
            ? null
            : () async {
                final err = await _c.onModelAdd!(sel.id, m.id);
                if (err != null || patch.isEmpty) return err;
                return _c.onModelConfigPatch?.call(sel.id, m.id, patch);
              },
        () => _mutateProvider(
          sel.id,
          (p) => p.models.contains(m.id)
              ? p
              : p
                    .copyWithModels([...p.models, m.id])
                    .copyWith(modelMeta: {...p.modelMeta, m.id: meta}),
        ),
      );
    }
  }

  /// Reference: ProviderTemplatePicker. Official templates first, then other
  /// templates, then a custom endpoint. Selecting one creates the provider
  /// with the template's base URL and API format prefilled; the user then
  /// enters the API key and discovers models.
  Widget _templatePicker() {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    // Host templates whose API type this app cannot speak are not offered.
    final catalog = [
      for (final x in _c.providerTemplates ?? providerTemplateCatalog)
        if (_formats.containsKey(x.apiFormat)) x,
    ];
    final official = catalog.where((x) => x.official).toList();
    final other = catalog.where((x) => !x.official).toList();

    Widget row({
      required Widget leading,
      required String title,
      String? subtitle,
      required VoidCallback onTap,
    }) {
      return Semantics(
        button: true,
        label: title,
        child: InkWell(
          onTap: _busy ? null : onTap,
          child: Container(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: 12,
              vertical: 8,
            ),
            decoration: BoxDecoration(
              border: Border(bottom: BorderSide(color: c.border, width: 0.5)),
            ),
            child: Row(
              children: [
                leading,
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.base.copyWith(color: c.foreground),
                      ),
                      if (subtitle != null)
                        Text(
                          subtitle,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: t.sm.copyWith(color: c.foregroundSubtle),
                        ),
                    ],
                  ),
                ),
                Icon(Icons.chevron_right, size: 18, color: c.foregroundSubtle),
              ],
            ),
          ),
        ),
      );
    }

    Widget groupTitle(String text) => Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 12, 12, 4),
      child: Text(
        text,
        style: t.sm.copyWith(
          color: c.foregroundSubtle,
          fontWeight: FontWeight.w600,
        ),
      ),
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_createError != null)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(16, 12, 16, 0),
            child: Text(
              l.settingsModelProviderProviderSaveFailure(
                l.settingsModelProviderAddPureCustom,
                _createError!,
              ),
              style: t.sm.copyWith(color: c.destructive),
            ),
          ),
        Row(
          children: [
            IconButton(
              tooltip: l.settingsModelProviderTemplatePickerBack,
              icon: Icon(Icons.arrow_back, size: 20, color: c.foreground),
              onPressed: () => setState(() => _picker = false),
            ),
            Expanded(
              child: Text(
                l.settingsModelProviderTemplatePickerTitle,
                style: t.base.copyWith(
                  color: c.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ),
        if (official.isNotEmpty) ...[
          groupTitle(l.settingsModelProviderTemplateGroupZhipu),
          for (final tpl in official)
            row(
              leading: _avatar(tpl.name),
              title: tpl.name,
              subtitle: tpl.baseUrl,
              onTap: () => _createFromTemplate(tpl),
            ),
        ],
        // Reference order (ProviderTemplatePicker.tsx): the "other" group
        // starts with the custom-provider card, then its templates.
        groupTitle(l.settingsModelProviderTemplateGroupOther),
        row(
          leading: CircleAvatar(
            radius: 16,
            backgroundColor: c.surface,
            child: Icon(Icons.add, size: 16, color: c.foregroundSubtle),
          ),
          title: l.settingsModelProviderAddPureCustom,
          subtitle: l.settingsModelProviderBaseUrlPlaceholder,
          onTap: _createCustom,
        ),
        for (final tpl in other)
          row(
            leading: _avatar(tpl.name),
            title: tpl.name,
            subtitle: tpl.baseUrl,
            onTap: () => _createFromTemplate(tpl),
          ),
      ],
    );
  }

  Widget _avatar(String name) => CircleAvatar(
    radius: 16,
    backgroundColor: context.colors.surface,
    child: Text(
      _initials(name),
      style: context.typography.sm.copyWith(
        color: context.colors.foreground,
        fontWeight: FontWeight.w600,
      ),
    ),
  );

  Future<void> _createFromTemplate(ProviderTemplateItem tpl) async {
    await _create(
      ProviderDraft(
        name: tpl.name,
        baseUrl: tpl.baseUrl,
        apiFormat: tpl.apiFormat,
      ),
    );
  }

  Future<void> _createCustom() =>
      _create(const ProviderDraft(name: '', baseUrl: ''));

  Future<void> _create(ProviderDraft draft) async {
    // The hub rejects an empty providerName, so a blank-name draft (pure custom)
    // gets the localized default; the user renames it on the card afterwards.
    final named = draft.name.trim().isEmpty
        ? ProviderDraft(
            name: widget.scope.l.settingsModelProviderAddPureCustom,
            baseUrl: draft.baseUrl,
            apiKey: draft.apiKey,
            apiFormat: draft.apiFormat,
            modelId: draft.modelId,
          )
        : draft;
    final hook = _c.onProviderCreate;
    final before = {for (final p in _c.providers) p.id};
    setState(() {
      _busy = true;
      _createError = null;
      _error = null;
    });
    String? err;
    if (hook == null) {
      final id = 'custom-${DateTime.now().microsecondsSinceEpoch}';
      _c.update((s) {
        s.providers = [
          ...s.providers,
          ProviderItem(
            id: id,
            name: named.name,
            status: ProviderStatus.notConfigured,
            baseUrl: named.baseUrl,
            apiFormat: named.apiFormat,
          ),
        ];
      });
      _selected = id;
    } else {
      err = await hook(named);
    }
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (err != null) {
        // Stay in the picker so the failure is on screen.
        _createError = err;
        return;
      }
      // Select the provider the hub just added (its id is new).
      final added = _c.providers.where((p) => !before.contains(p.id)).firstOrNull;
      if (added != null) {
        _selected = added.id;
        _loaded = null;
      }
      _picker = false;
    });
  }
}


/// Intrinsic-dimension-safe reorderable column (ReorderableListView's
/// shrink-wrapping viewport cannot live inside the card's IntrinsicHeight).
/// Long-press starts a drag; dropping on another row moves the item before
/// that row, dropping on the trailing target moves it to the end.
class _ReorderColumn extends StatefulWidget {
  const _ReorderColumn({
    required this.itemCount,
    required this.itemKey,
    required this.itemBuilder,
    required this.onReorder,
    required this.feedbackWidth,
    this.feedbackText,
    this.axis = Axis.vertical,
  });
  final int itemCount;
  final String Function(int index) itemKey;
  final Widget Function(int index) itemBuilder;
  final void Function(int oldIndex, int newIndex) onReorder;
  final double feedbackWidth;
  final String Function(int index)? feedbackText;

  /// Which way the list runs. The rail is vertical; the phone's provider strip
  /// is the same reorderable list laid out along the row.
  final Axis axis;

  @override
  State<_ReorderColumn> createState() => _ReorderColumnState();
}

class _ReorderColumnState extends State<_ReorderColumn> {
  int? _hover;

  Widget _target(int index, Widget child) {
    final c = context.colors;
    return DragTarget<int>(
      onWillAcceptWithDetails: (d) {
        setState(() => _hover = index);
        return true;
      },
      onLeave: (_) => setState(() => _hover = null),
      onAcceptWithDetails: (d) {
        setState(() => _hover = null);
        widget.onReorder(d.data, index);
      },
      builder: (ctx, _, __) => Flex(
        direction: widget.axis,
        mainAxisSize: MainAxisSize.min,
        children: [
          if (_hover == index)
            widget.axis == Axis.horizontal
                ? Container(width: 2, height: 40, color: c.primary)
                : Container(height: 2, color: c.primary),
          LongPressDraggable<int>(
            data: index,
            feedback: Material(
              color: c.card,
              borderRadius: BorderRadius.circular(8),
              child: SizedBox(
                width: widget.feedbackWidth,
                child: Padding(
                  padding: const EdgeInsets.all(8),
                  child: Text(
                    widget.feedbackText?.call(index) ??
                        widget.itemKey(index),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.base.copyWith(
                      color: c.foreground,
                    ),
                  ),
                ),
              ),
            ),
            childWhenDragging: Opacity(opacity: 0.4, child: child),
            child: child,
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Flex(
      direction: widget.axis,
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < widget.itemCount; i++)
          _target(
            i,
            KeyedSubtree(
              key: ValueKey(widget.itemKey(i)),
              child: widget.itemBuilder(i),
            ),
          ),
        DragTarget<int>(
          onWillAcceptWithDetails: (d) {
            setState(() => _hover = widget.itemCount);
            return true;
          },
          onLeave: (_) => setState(() => _hover = null),
          onAcceptWithDetails: (d) {
            setState(() => _hover = null);
            widget.onReorder(d.data, widget.itemCount);
          },
          builder: (ctx, _, __) => widget.axis == Axis.horizontal
              ? SizedBox(
                  width: 8,
                  child: _hover == widget.itemCount
                      ? Container(width: 2, height: 40, color: c.primary)
                      : null,
                )
              : SizedBox(
                  height: 8,
                  child: _hover == widget.itemCount
                      ? Container(height: 2, color: c.primary)
                      : null,
                ),
        ),
      ],
    );
  }
}

/// API format for a provider. Reference ProviderApiFormatSelect: one
/// full-width select under its label, one row per format, each row labelled
/// "<title> (<path>)".
class _FormatPicker extends StatelessWidget {
  const _FormatPicker({required this.value, this.onChanged});
  final String value;
  final ValueChanged<String>? onChanged;

  /// REST path each format speaks, shown in the option label.
  /// google-liveapi has none: the engine talks to it over a WebSocket and
  /// only Discover and test use the REST models resource. It stays
  /// selectable here because our engine speaks it (the backend maps the
  /// format to its GoogleLive client); the reference makes its Live format
  /// display-only, which would hide a working transport.
  static const _paths = <String, String>{
    'openai-chat-completions': '/chat/completions',
    'openai-responses': '/responses',
    'anthropic-messages': '/v1/messages',
  };

  @override
  Widget build(BuildContext context) {
    // Deliberate choice, not a fallback: a stored format we do not know is
    // shown as it is and cannot be changed, so a save cannot silently rewrite
    // how the provider talks to its host.
    if (!_formats.containsKey(value)) {
      return SettingsSelect<String>(
        value: value,
        options: [(value: value, label: value)],
        onChanged: null,
      );
    }
    return SettingsSelect<String>(
      value: value,
      options: [
        for (final e in _formats.entries)
          (value: e.key, label: _labelFor(e.key, e.value)),
      ],
      onChanged: onChanged,
    );
  }

  static String _labelFor(String key, String title) {
    final path = _paths[key];
    return path == null ? title : '$title ($path)';
  }
}

class _FormatChip extends StatelessWidget {
  const _FormatChip({
    required this.label,
    required this.selected,
    this.onTap,
    this.locked = false,
  });
  final String label;
  final bool selected;
  final VoidCallback? onTap;

  /// Selected and not changeable, with a lock beside the label. The reference
  /// draws its text modality this way (ProviderModelModalityOptions.tsx:
  /// `disabled={modality === "text"}`, a lock icon, `aria-pressed` true): text
  /// input is what every model has, so it is a fact rather than a choice.
  final bool locked;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return GestureDetector(
      onTap: locked ? null : onTap,
      child: Container(
        constraints: const BoxConstraints(minHeight: 32),
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 12,
          vertical: 6,
        ),
        decoration: BoxDecoration(
          color: selected ? c.selected : c.surface,
          borderRadius: BorderRadius.circular(8),
          border: Border.all(
            color: selected
                ? c.foregroundSubtle.withValues(alpha: 0.5)
                // Same rule as the capability chips: an unselected modality is
                // selectable, so its outline must not read as disabled.
                : c.foregroundSubtle.withValues(alpha: 0.45),
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              label,
              style: t.sm.copyWith(
                color: selected
                    ? c.foreground
                    : c.foreground.withValues(alpha: 0.82),
                fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
              ),
            ),
            if (locked) ...[
              const SizedBox(width: 6),
              Icon(Icons.lock_outline, size: 14, color: c.foregroundSubtle),
            ],
          ],
        ),
      ),
    );
  }
}

/// One declared capability (reference ProviderModelMetadataFields.tsx
/// BooleanModelOption): a checkbox and a label, one control per property, so
/// the answer is visible without opening anything else.
class _CapabilityToggle extends StatelessWidget {
  const _CapabilityToggle({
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
    final t = context.typography;
    return Semantics(
      checked: selected,
      child: GestureDetector(
        onTap: onTap,
        child: Container(
          constraints: const BoxConstraints(minHeight: 32),
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 12,
            vertical: 6,
          ),
          decoration: BoxDecoration(
            color: selected ? c.selected : c.surface,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(
              color: selected
                  ? c.foregroundSubtle.withValues(alpha: 0.5)
                  // An off chip is available, not disabled: its outline has to
                  // read as a control at rest rather than as a hole in the row.
                  : c.foregroundSubtle.withValues(alpha: 0.45),
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 14,
                height: 14,
                decoration: BoxDecoration(
                  color: selected ? c.primary : c.surface,
                  borderRadius: BorderRadius.circular(3),
                  border: Border.all(color: selected ? c.primary : c.border),
                ),
                child: selected
                    ? Icon(Icons.check, size: 10, color: c.primaryForeground)
                    : null,
              ),
              const SizedBox(width: 6),
              Text(
                label,
                style: t.sm.copyWith(
                  // Off is legible; on is the brighter of the two. A state chip
                  // that is only readable when it is on cannot be told from a
                  // disabled one.
                  color: selected
                      ? c.foreground
                      : c.foreground.withValues(alpha: 0.82),
                  fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ModelDraft {
  const _ModelDraft({
    required this.id,
    required this.label,
    required this.meta,
    this.patch,
  });
  final String id;
  final String label;
  final ProviderModelMeta meta;

  /// What the host is asked to store. With smart configuration on it holds the
  /// switch and only the fields the user touched, so a field he never touched
  /// keeps following the recommendation instead of being frozen at today's
  /// value by the act of saving.
  final Map<String, Object?>? patch;
}

/// Reference: ProviderModelMetadataDialog. Model id, display name, context
/// window, max output tokens, input modalities (text required; output is
/// text-only per the reference help), and an advanced section with ordered
/// reasoning levels and a reasoning parameter mapping.
class _ModelEditorSheet extends StatefulWidget {
  const _ModelEditorSheet({
    required this.l,
    required this.providerId,
    required this.existing,
    required this.initialLabel,
    required this.initialMeta,
    this.resolve,
  });
  final ReevL10n l;
  final String providerId;
  final String? existing;
  final String initialLabel;
  final ProviderModelMeta initialMeta;

  /// `provider-settings.resolveModelConfig` through the app's hook. Null hides
  /// the switch: without a host that can answer, a switch would be a value
  /// nothing reads.
  final Future<ProviderModelResolution?> Function(String, String)? resolve;

  @override
  State<_ModelEditorSheet> createState() => _ModelEditorSheetState();
}

class _ModelEditorSheetState extends State<_ModelEditorSheet> {
  late final _id = TextEditingController(text: widget.existing ?? '');
  late final _label = TextEditingController(text: widget.initialLabel);
  late final _context = TextEditingController(
    text: widget.initialMeta.contextWindow?.toString() ?? '',
  );
  late final _maxOutput = TextEditingController(
    text: widget.initialMeta.maxOutputTokens?.toString() ?? '',
  );
  late final _mapping = TextEditingController(
    text: widget.initialMeta.reasoningMapping,
  );

  /// Text is in the set from the start and cannot leave it (reference:
  /// createProviderModelDraftValues defaults supportsText to true and the text
  /// option is drawn selected and disabled).
  late final Set<String> _inputs = {
    ...widget.initialMeta.inputModalities,
    'text',
  };
  // Declared capabilities (reference: the capabilities group in
  // ProviderModelMetadataDialog, three BooleanModelOption switches).
  late bool _jsonSchemaOutput = widget.initialMeta.supportsJsonSchemaOutput;
  late bool _nativeWebSearch = widget.initialMeta.supportsNativeWebSearch;
  late bool _midConversationSystem =
      widget.initialMeta.supportsMidConversationSystem;
  late final List<String> _levels = [...widget.initialMeta.reasoningLevels];

  /// Reference (ProviderModelReasoningLevelEditor): a level edits in place.
  /// The index is into [_levels]; `_levels.length` means the add field at the
  /// end of the row is open.
  final _levelEdit = TextEditingController();
  int? _editingLevel;

  void _beginLevelEdit(int index) {
    final value = index < _levels.length ? _levels[index] : '';
    setState(() {
      _editingLevel = index;
      _levelEdit.value = TextEditingValue(
        text: value,
        selection: TextSelection.collapsed(offset: value.length),
      );
    });
  }

  void _cancelLevelEdit() {
    setState(() {
      _editingLevel = null;
      _levelEdit.clear();
    });
  }

  /// Reference commitEdit: empty and duplicate commits change nothing, and
  /// committing a level unchanged is not an edit at all - opening a level to
  /// look at it must not rewrite the list.
  void _commitLevelEdit() {
    final index = _editingLevel;
    if (index == null) return;
    final value = _levelEdit.text.trim();
    final duplicate = _levels.asMap().entries.any(
      (entry) => entry.key != index && entry.value == value,
    );
    if (value.isEmpty || duplicate) {
      _cancelLevelEdit();
      return;
    }
    if (index < _levels.length && _levels[index] == value) {
      _cancelLevelEdit();
      return;
    }
    setState(() {
      if (index >= _levels.length) {
        _levels.add(value);
      } else {
        _levels[index] = value;
      }
      _touched.add('reasoningLevels');
      _editingLevel = null;
      _levelEdit.clear();
    });
  }

  /// Reference move(from, to): the dragged level takes the target's index.
  void _moveLevel(int from, int to) {
    if (from == to ||
        from < 0 ||
        to < 0 ||
        from >= _levels.length ||
        to >= _levels.length) {
      return;
    }
    setState(() {
      final value = _levels.removeAt(from);
      _levels.insert(to, value);
      _touched.add('reasoningLevels');
    });
  }

  /// Reference: the delete control is disabled at one level, because a model
  /// with no levels left has no reasoning control at all.
  void _deleteLevel(int index) {
    if (_levels.length <= 1) return;
    setState(() {
      _levels.removeAt(index);
      _editingLevel = null;
      _levelEdit.clear();
      _touched.add('reasoningLevels');
    });
  }

  /// The inline field for a level, shared by the rename path and the add path.
  Widget _levelField() => SizedBox(
        width: 132,
        child: Focus(
          onFocusChange: (hasFocus) {
            if (!hasFocus && _editingLevel != null) _commitLevelEdit();
          },
          child: ReevTextField(
            key: const ValueKey('reasoning-level-input'),
            controller: _levelEdit,
            autofocus: true,
            mobileInputSafe: false,
            onSubmitted: (_) => _commitLevelEdit(),
          ),
        ),
      );

  Widget _levelChip(int index, ReevL10n l) {
    if (_editingLevel == index) return _levelField();
    return DragTarget<int>(
      onWillAcceptWithDetails: (details) => details.data != index,
      onAcceptWithDetails: (details) => _moveLevel(details.data, index),
      builder: (context, candidate, rejected) {
        final chip = _levelChipBox(index, l, highlighted: candidate.isNotEmpty);
        return LongPressDraggable<int>(
          data: index,
          feedback: Material(type: MaterialType.transparency, child: chip),
          childWhenDragging: Opacity(opacity: 0.4, child: chip),
          child: chip,
        );
      },
    );
  }

  Widget _levelChipBox(int index, ReevL10n l, {required bool highlighted}) {
    final c = context.colors;
    final t = context.typography;
    return Container(
      constraints: const BoxConstraints(minHeight: 32),
      padding: EdgeInsetsDirectional.only(
        start: 12,
        end: _levels.length > 1 ? 4 : 12,
      ),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: highlighted ? c.foregroundSubtle : c.border),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => _beginLevelEdit(index),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: Text(
                _levels[index],
                style: t.sm.copyWith(color: c.foreground),
              ),
            ),
          ),
          IconButton(
            visualDensity: VisualDensity.compact,
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
            tooltip: l.settingsModelProviderReasoningLevelDelete,
            icon: Icon(Icons.close, size: 16, color: c.foregroundSubtle),
            onPressed: _levels.length <= 1 ? null : () => _deleteLevel(index),
          ),
        ],
      ),
    );
  }

  bool _advanced = false;
  String? _error;

  /// Smart configuration. The recommendation, whether the model follows it, and
  /// the fields the user has edited by hand. Tracking is per field and not one
  /// dirty flag: a single boolean throws away the difference between a field he
  /// chose and a field the host suggested, which is the distinction this feature
  /// exists to show. The set lives in state, so it survives every rebuild.
  late bool _smart = widget.initialMeta.useRecommendedConfig;
  late ProviderModelMeta? _baseline = widget.initialMeta.inherited;
  final Set<String> _touched = <String>{};
  bool _resolving = false;

  @override
  void initState() {
    super.initState();
    if (widget.existing != null) {
      // The row's baseline can be stale (the host's rules move), so ask once on
      // open rather than trusting what the list was built with.
      WidgetsBinding.instance.addPostFrameCallback((_) => _resolve());
    }
  }

  /// Ask the host for this identity's recommendation. The switch is disabled
  /// while the round trip is out: a switch that reports a value before the host
  /// has answered is the same defect as one nothing reads.
  Future<void> _resolve() async {
    final resolve = widget.resolve;
    final id = _id.text.trim();
    if (resolve == null || id.isEmpty) return;
    setState(() => _resolving = true);
    final answer = await resolve(widget.providerId, id);
    if (!mounted) return;
    setState(() {
      _resolving = false;
      if (answer == null) return;
      _baseline = answer.inherited;
      _smart = answer.useRecommendedConfig;
      _applyBaseline();
    });
  }

  /// Fill the fields the user has not touched from the recommendation.
  void _applyBaseline() {
    final b = _baseline;
    if (b == null || !_smart) return;
    if (!_touched.contains('contextWindow') && b.contextWindow != null) {
      _context.text = '${b.contextWindow}';
    }
    if (!_touched.contains('maxOutputTokens') && b.maxOutputTokens != null) {
      _maxOutput.text = '${b.maxOutputTokens}';
    }
    if (!_touched.contains('inputModalities') && b.inputModalities.isNotEmpty) {
      _inputs
        ..clear()
        ..addAll(b.inputModalities);
    }
    if (!_touched.contains('reasoningLevels') && b.reasoningLevels.isNotEmpty) {
      _levels
        ..clear()
        ..addAll(b.reasoningLevels);
    }
    if (!_touched.contains('reasoningMapping') &&
        b.reasoningMapping.isNotEmpty) {
      _mapping.text = b.reasoningMapping;
    }
  }

  /// Reference: ModelSmartConfigSwitch. Off means every field is the user's own;
  /// on means the untouched ones follow the recommendation. With no baseline
  /// there is nothing to follow, so the switch shows off and disabled rather
  /// than claiming a recommendation the host does not have.
  Widget _smartConfigRow() {
    final l = widget.l;
    final c = context.colors;
    final t = context.typography;
    final available = _baseline != null && !_resolving;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              // Reference: ModelConfigHelp, the help behind an icon rather than
              // a paragraph. The text is four lines on a phone and would push
              // the fields it explains off the sheet.
              child: Row(
                children: [
                  Flexible(
                    child: Text(
                      l.settingsModelProviderFollowRecommendedConfig,
                      style: t.base.copyWith(color: c.foreground),
                    ),
                  ),
                  const SizedBox(width: 4),
                  Tooltip(
                    message: l.settingsModelProviderHelpFollowRecommendedConfig,
                    triggerMode: TooltipTriggerMode.tap,
                    child: Icon(
                      Icons.info_outline,
                      size: 16,
                      color: c.foregroundSubtle,
                    ),
                  ),
                ],
              ),
            ),
            if (_resolving)
              const Padding(
                padding: EdgeInsetsDirectional.only(end: 8, top: 4),
                child: SizedBox(
                  width: 16,
                  height: 16,
                  child: CircularProgressIndicator(strokeWidth: 2),
                ),
              ),
            Switch(
              key: const ValueKey('smart-config-switch'),
              value: _smart && _baseline != null,
              onChanged: available
                  ? (v) => setState(() {
                        _smart = v;
                        // Turning it back on refills only the fields he has not
                        // touched; turning it off rewrites nothing under him.
                        if (v) _applyBaseline();
                      })
                  : null,
            ),
          ],
        ),
        // The switch is off because there is no baseline to apply, not because
        // he chose it. Say what is missing instead of leaving it inert.
        if (_baseline == null)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: 4, end: 8),
            child: Text(
              l.settingsModelProviderSmartConfigSignIn,
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
          ),
      ],
    );
  }

  @override
  void dispose() {
    _id.dispose();
    _label.dispose();
    _context.dispose();
    _maxOutput.dispose();
    _mapping.dispose();
    _levelEdit.dispose();
    super.dispose();
  }

  int? _parsePositive(String text) {
    if (text.trim().isEmpty) return null;
    final v = int.tryParse(text.trim());
    if (v == null || v <= 0) return -1;
    return v;
  }

  void _save() {
    final l = widget.l;
    final id = _id.text.trim();
    if (id.isEmpty) {
      setState(() => _error = l.settingsModelProviderModelMetadataInvalidId);
      return;
    }
    final cw = _parsePositive(_context.text);
    if (cw == -1) {
      setState(
        () => _error = l.settingsModelProviderModelMetadataInvalidContextWindow,
      );
      return;
    }
    final mo = _parsePositive(_maxOutput.text);
    if (mo == -1) {
      setState(
        () =>
            _error = l.settingsModelProviderModelMetadataInvalidMaxOutputTokens,
      );
      return;
    }
    if (!_inputs.contains('text')) {
      setState(
        () =>
            _error = l.settingsModelProviderModelMetadataInvalidInputModalities,
      );
      return;
    }
    final seen = <String>{};
    if (_levels.any((x) => x.trim().isEmpty || !seen.add(x))) {
      setState(
        () => _error =
            l.settingsModelProviderModelMetadataInvalidReasoningLevelValues,
      );
      return;
    }
    // An empty mapping is not a broken one: it means this model has no
    // mapping. That is a state both sides already handle - the host deletes the
    // key on a null (setPersonalModelConfig) and the resolver defaults a
    // missing map to `{}` (rules.rs finish), so nothing is compiled and no
    // field is written to the body. Only text that does not compile is refused
    // here, so a map the engine could not compile never gets persisted.
    final mapping = _mapping.text.trim();
    if (mapping.isNotEmpty && reasoningMapProblem(mapping) != null) {
      setState(
        () => _error =
            l.settingsModelProviderModelMetadataInvalidReasoningLevelMap,
      );
      return;
    }
    final meta = ProviderModelMeta(
      contextWindow: cw,
      maxOutputTokens: mo,
      enabled: widget.initialMeta.enabled,
      inputModalities: _inputs,
      reasoningLevels: _levels,
      reasoningMapping: mapping,
      supportsJsonSchemaOutput: _jsonSchemaOutput,
      supportsNativeWebSearch: _nativeWebSearch,
      supportsMidConversationSystem: _midConversationSystem,
      useRecommendedConfig: _smart,
      inherited: _baseline,
    );
    // Following the recommendation means writing only what he decided: the
    // switch and the fields he touched. A cleared field is written as null,
    // which is how the host deletes an override. Manual means every field is
    // his, so all of them are written.
    final patch = <String, Object?>{
      'useRecommendedConfig': _smart,
      if (!_smart) ...{
        'contextWindow': cw,
        'maxOutputTokens': mo,
        'inputModalities': _inputs.toList()..sort(),
        'reasoningLevels': _levels,
        // Empty means no mapping: null deletes the stored one instead of
        // storing an empty expression, which the resolver would try to compile.
        'reasoningMapping': mapping.isEmpty ? null : mapping,
        'supportsJsonSchemaOutput': _jsonSchemaOutput,
        'supportsNativeWebSearch': _nativeWebSearch,
        'supportsMidConversationSystem': _midConversationSystem,
      } else ...{
        if (_touched.contains('contextWindow')) 'contextWindow': cw,
        if (_touched.contains('maxOutputTokens')) 'maxOutputTokens': mo,
        if (_touched.contains('inputModalities'))
          'inputModalities': _inputs.toList()..sort(),
        if (_touched.contains('reasoningLevels')) 'reasoningLevels': _levels,
        if (_touched.contains('reasoningMapping'))
          'reasoningMapping': mapping.isEmpty ? null : mapping,
        if (_touched.contains('supportsJsonSchemaOutput'))
          'supportsJsonSchemaOutput': _jsonSchemaOutput,
        if (_touched.contains('supportsNativeWebSearch'))
          'supportsNativeWebSearch': _nativeWebSearch,
        if (_touched.contains('supportsMidConversationSystem'))
          'supportsMidConversationSystem': _midConversationSystem,
      },
    };
    Navigator.of(context).pop(
      _ModelDraft(id: id, label: _label.text.trim(), meta: meta, patch: patch),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.l;
    final c = context.colors;
    final t = context.typography;
    final bottom = MediaQuery.of(context).viewInsets.bottom;

    Widget field(
      String label,
      TextEditingController controller, {
      String? hint,
      bool readOnly = false,
      String? fieldKey,
    }) {
      final input = ReevTextField(
        controller: controller,
        hint: hint,
        mobileInputSafe: false,
        onChanged: fieldKey == null
            ? null
            : (_) => setState(() => _touched.add(fieldKey)),
      );
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(label, style: t.base.copyWith(color: c.foregroundSubtle)),
          const SizedBox(height: 4),
          if (readOnly)
            Opacity(opacity: 0.6, child: IgnorePointer(child: input))
          else
            input,
        ],
      );
    }

    return Padding(
      padding: EdgeInsets.only(bottom: bottom),
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              l.settingsModelProviderEditModel,
              style: t.lg.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: 4),
            Text(
              l.settingsModelProviderEditModelDescription,
              style: t.sm.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 16),
            _smartConfigRow(),
            const SizedBox(height: 16),
            field(
              l.settingsModelProviderModelId,
              _id,
              readOnly: widget.existing != null,
            ),
            const SizedBox(height: 12),
            field(l.settingsModelProviderModelDisplayName, _label),
            const SizedBox(height: 12),
            field(
              l.settingsModelProviderContextWindow,
              _context,
              fieldKey: 'contextWindow',
            ),
            const SizedBox(height: 12),
            field(
              l.settingsModelProviderMaxOutputTokens,
              _maxOutput,
              fieldKey: 'maxOutputTokens',
            ),
            const SizedBox(height: 16),
            Text(
              l.settingsModelProviderInputModalities,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 4),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: [
                for (final m in _modalities)
                  _FormatChip(
                    label: switch (m) {
                      'text' => l.settingsModelProviderModalityText,
                      'image' => l.settingsModelProviderModalityImage,
                      'video' => l.settingsModelProviderModalityVideo,
                      'audio' => l.settingsModelProviderModalityAudio,
                      _ => l.settingsModelProviderModalityPdf,
                    },
                    selected: _inputs.contains(m),
                    locked: m == 'text',
                    onTap: () => setState(() {
                      _touched.add('inputModalities');
                      if (_inputs.contains(m)) {
                        _inputs.remove(m);
                      } else {
                        _inputs.add(m);
                      }
                    }),
                  ),
              ],
            ),
            const SizedBox(height: 12),
            Text(
              l.settingsModelProviderOutputModalities,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
            const SizedBox(height: 4),
            Align(
              alignment: AlignmentDirectional.centerStart,
              // Text output is the only output the app has: the engine's output
              // format schema is {supportsText} alone, and every surface that
              // renders a turn renders text. So it is a fact, drawn the same way
              // as text input - selected, locked, untappable - instead of a
              // choice the user cannot make.
              child: _FormatChip(
                label: l.settingsModelProviderModalityText,
                selected: true,
                locked: true,
              ),
            ),
            const SizedBox(height: 16),
            InkWell(
              borderRadius: BorderRadius.circular(8),
              onTap: () => setState(() => _advanced = !_advanced),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 8),
                child: Row(
                  children: [
                    // keyboard_arrow_right carries no matchTextDirection, so
                    // the framework does not mirror it: the direction branch and
                    // the ltr pin are the only flip here, and without them the
                    // closed arrow points back against the reading direction in
                    // Arabic. See packages/reev_l10n/README.md, "Directional
                    // glyphs", for when a branch is the right answer.
                    Icon(
                      _advanced
                          ? Icons.keyboard_arrow_down
                          : (Directionality.of(context) == TextDirection.rtl
                              ? Icons.keyboard_arrow_left
                              : Icons.keyboard_arrow_right),
                      key: const ValueKey('model-advanced-chevron'),
                      textDirection: TextDirection.ltr,
                      size: 18,
                      color: c.foregroundSubtle,
                    ),
                    const SizedBox(width: 6),
                    // The reference calls this trigger "Advanced settings"
                    // (ModelEditorAdvanced.tsx) because it holds more than the
                    // levels: capabilities, and the mapping below them.
                    Text(
                      l.settingsModelProviderAdvancedConfig,
                      style: t.base.copyWith(color: c.foreground),
                    ),
                  ],
                ),
              ),
            ),
            if (_advanced) ...[
              Text(
                l.settingsModelProviderCapabilities,
                style: t.base.copyWith(color: c.foregroundSubtle),
              ),
              const SizedBox(height: 4),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  _CapabilityToggle(
                    label: l.settingsModelProviderSupportsJsonSchemaOutput,
                    selected: _jsonSchemaOutput,
                    onTap: () =>
                        setState(() {
                          _jsonSchemaOutput = !_jsonSchemaOutput;
                          _touched.add('supportsJsonSchemaOutput');
                        }),
                  ),
                  _CapabilityToggle(
                    label: l.settingsModelProviderSupportsNativeWebSearch,
                    selected: _nativeWebSearch,
                    onTap: () =>
                        setState(() {
                          _nativeWebSearch = !_nativeWebSearch;
                          _touched.add('supportsNativeWebSearch');
                        }),
                  ),
                  _CapabilityToggle(
                    label: l.settingsModelProviderSupportsMidConversationSystem,
                    selected: _midConversationSystem,
                    onTap: () => setState(
                        () {
                          _midConversationSystem = !_midConversationSystem;
                          _touched.add('supportsMidConversationSystem');
                        }),
                  ),
                ],
              ),
              const SizedBox(height: 16),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  for (var i = 0; i < _levels.length; i++) _levelChip(i, l),
                  if (_editingLevel == _levels.length)
                    _levelField()
                  else
                    SettingsPillButton(
                      label: l.settingsModelProviderReasoningLevelAdd,
                      icon: Icons.add,
                      onPressed: () => _beginLevelEdit(_levels.length),
                    ),
                ],
              ),
              const SizedBox(height: 12),
              field(
                l.settingsModelProviderReasoningLevelMapping,
                _mapping,
                hint: l.settingsModelProviderReasoningLevelMappingHint,
                fieldKey: 'reasoningMapping',
              ),
            ],
            if (_error != null) ...[
              const SizedBox(height: 8),
              Text(_error!, style: t.sm.copyWith(color: c.destructive)),
            ],
            const SizedBox(height: 16),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                SettingsPillButton(
                  label: l.settingsModelProviderCancel,
                  onPressed: () => Navigator.of(context).pop(),
                ),
                const SizedBox(width: 8),
                SettingsPillButton(
                  label: l.settingsModelProviderSave,
                  primary: true,
                  onPressed: _save,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Reference: model-list fetch after the API key is saved (the "discover
/// models" flow). Searches the fetched list, shows each row with its input /
/// output / context labels, and returns the selected entries.
class _DiscoverSheet extends StatefulWidget {
  const _DiscoverSheet({
    required this.l,
    required this.fetch,
    this.providerName = '',
    this.test,
  });
  final ReevL10n l;
  final String providerName;

  /// Per-model connectivity test (null: the host has none, no button).
  final Future<String?> Function(String modelId)? test;
  final Future<List<DiscoveredModelItem>?> Function()? fetch;

  @override
  State<_DiscoverSheet> createState() => _DiscoverSheetState();
}

class _DiscoverSheetState extends State<_DiscoverSheet> {
  final _search = TextEditingController();
  List<DiscoveredModelItem>? _models;
  final Set<String> _selected = {};
  bool _loading = true;
  String? _failure;
  final Set<String> _testing = {};

  /// modelId -> error text, null when the test passed.
  final Map<String, String?> _results = {};

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _testModel(String modelId) async {
    final test = widget.test;
    if (test == null || _testing.contains(modelId)) return;
    setState(() {
      _testing.add(modelId);
      _results.remove(modelId);
    });
    String? err;
    try {
      err = await test(modelId);
    } catch (e) {
      err = '$e'.replaceFirst('Exception: ', '');
    }
    if (!mounted) return;
    setState(() {
      _testing.remove(modelId);
      _results[modelId] = err;
    });
  }

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final fetch = widget.fetch;
    if (fetch == null) {
      setState(() {
        _models = null;
        _failure = widget.l.settingsModelProviderTestModelProviderUnavailable;
        _loading = false;
      });
      return;
    }
    setState(() {
      _loading = true;
      _failure = null;
    });
    List<DiscoveredModelItem>? result;
    String? failure;
    try {
      result = await fetch();
      if (result == null) failure = widget.l.settingsModelProviderTestModelFailed;
    } catch (e) {
      failure = '$e'.replaceFirst('Exception: ', '');
    }
    if (!mounted) return;
    setState(() {
      _models = result;
      _failure = failure;
      _loading = false;
    });
  }

  /// Discovery ids arrive as `models/<name>`. The row shows the model name
  /// and keeps the full id for selection, test calls and keys.
  static String _displayId(String id) =>
      id.startsWith('models/') ? id.substring('models/'.length) : id;

  @override
  Widget build(BuildContext context) {
    final l = widget.l;
    final c = context.colors;
    final t = context.typography;
    final bottom = MediaQuery.of(context).viewInsets.bottom;
    final query = _search.text.trim().toLowerCase();
    final visible = [
      for (final m in _models ?? const <DiscoveredModelItem>[])
        if (query.isEmpty || m.id.toLowerCase().contains(query)) m,
    ];

    return Padding(
      padding: EdgeInsets.only(bottom: bottom),
      child: SizedBox(
        height: MediaQuery.of(context).size.height * 0.7,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l.settingsModelProviderDiscoveryTitle,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    l.settingsModelProviderDiscoveryDescription,
                    style: t.sm.copyWith(color: c.foregroundSubtle),
                  ),
                  const SizedBox(height: 12),
                  ReevTextField(
                    controller: _search,
                    hint: l.settingsModelProviderDiscoverySearch,
                    mobileInputSafe: false,
                    onChanged: (_) => setState(() {}),
                  ),
                ],
              ),
            ),
            Expanded(
              child: _loading
                  ? const Center(child: CircularProgressIndicator())
                  : visible.isEmpty
                  ? Center(
                      child: Padding(
                        padding: const EdgeInsets.all(24),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              _failure ??
                                  (_models == null
                                      ? l.settingsModelProviderDiscoveryEmpty
                                      : l.settingsModelProviderModelsEmpty),
                              textAlign: TextAlign.center,
                              style: t.base.copyWith(
                                color: _failure != null
                                    ? c.destructive
                                    : c.foregroundSubtle,
                              ),
                            ),
                            if (widget.fetch != null) ...[
                              const SizedBox(height: 12),
                              SettingsPillButton(
                                label: l.settingsModelProviderRefresh,
                                icon: Icons.refresh,
                                onPressed: _load,
                              ),
                            ],
                          ],
                        ),
                      ),
                    )
                  : ListView.builder(
                      itemCount: visible.length,
                      itemBuilder: (ctx, i) {
                        final m = visible[i];
                        final on = _selected.contains(m.id);
                        final tested = _results.containsKey(m.id);
                        final testErr = _results[m.id];
                        return CheckboxListTile(
                          secondary: widget.test == null
                              ? null
                              : _testing.contains(m.id)
                              ? const SizedBox(
                                  width: 18,
                                  height: 18,
                                  child: CircularProgressIndicator(
                                    strokeWidth: 2,
                                  ),
                                )
                              : IconButton(
                                  key: ValueKey('discover.test.${m.id}'),
                                  visualDensity: VisualDensity.compact,
                                  tooltip: l.settingsModelProviderTestModel,
                                  icon: Icon(
                                    Icons.speed,
                                    size: 18,
                                    color: c.foregroundSubtle,
                                  ),
                                  onPressed: () => _testModel(m.id),
                                ),
                          value: on,
                          onChanged: (_) => setState(() {
                            if (on) {
                              _selected.remove(m.id);
                            } else {
                              _selected.add(m.id);
                            }
                          }),
                          title: Text(
                            _displayId(m.id),
                            style: t.base.copyWith(
                              color: c.foreground,
                              fontFamily: 'monospace',
                            ),
                          ),
                          subtitle: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                          Text(
                            [
                              if (m.inputLabel.isNotEmpty)
                                '${l.settingsModelProviderDiscoveryInputLabel}: ${m.inputLabel}',
                              if (m.outputLabel.isNotEmpty)
                                '${l.settingsModelProviderDiscoveryOutputLabel}: ${m.outputLabel}',
                              '${l.settingsModelProviderDiscoveryContextLabel}: ${m.contextWindow ?? l.settingsModelProviderDiscoveryContextUnset}',
                            ].join('  ·  '),
                            style: t.sm.copyWith(color: c.foregroundSubtle),
                          ),
                              if (tested)
                                Text(
                                  key: ValueKey('discover.result.${m.id}'),
                                  testErr == null
                                      ? l.settingsModelProviderTestModelSuccessWithIdentity(
                                          widget.providerName,
                                          m.id,
                                        )
                                      : l.settingsModelProviderTestModelFailedWithIdentity(
                                          widget.providerName,
                                          m.id,
                                          testErr,
                                        ),
                                  style: t.sm.copyWith(
                                    color: testErr == null
                                        ? c.success
                                        : c.destructive,
                                  ),
                                ),
                            ],
                          ),
                        );
                      },
                    ),
            ),
            Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  SettingsPillButton(
                    label: l.settingsModelProviderCancel,
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                  const SizedBox(width: 8),
                  SettingsPillButton(
                    label: l.settingsModelProviderDiscoveryAdd,
                    primary: true,
                    onPressed: _selected.isEmpty
                        ? null
                        : () => Navigator.of(context).pop([
                            for (final m in _models ?? const <DiscoveredModelItem>[])
                              if (_selected.contains(m.id)) m,
                          ]),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The reference's vision pill (ModelInputCapabilityBadge.tsx): a rounded
/// outline, one size down from the context-window badge beside it. It is kept
/// apart from [SettingsBadge] because the reference draws the two differently
/// on purpose - mono and rounded-md for the window, a pill for the capability.
class _VisionBadge extends StatelessWidget {
  const _VisionBadge(this.label);

  final String label;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(999),
        // The reference's raw border (border, 1.2:1 on this surface) leaves an
        // outline you cannot see and a label you have to hunt for; this pill
        // carries state - the model takes images - so it gets the same
        // treatment the capability chips got: a visible edge and a label at
        // 82% foreground.
        border: Border.all(color: c.foregroundSubtle),
      ),
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 5,
          vertical: 1,
        ),
        child: Text(
          label,
          style: context.typography.xs.copyWith(
            color: c.foreground.withValues(alpha: 0.82),
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
    );
  }
}
