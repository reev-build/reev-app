import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Skills page, ported from the z.ai reference (ui/src/settings/
/// SkillsSection.tsx), adapted to mobile. Structure, as the reference
/// renders it:
/// - search, then an "Installed" group whose header carries the refresh /
///   import / new-skill actions and holds every non-plugin skill (builtin,
///   user, workspace together); then one group per plugin (key pluginId,
///   title pluginName);
/// - a row is avatar (plugin initial, else the wand tile), name,
///   description, and for non-plugin skills an enable switch and delete;
///   plugin-managed skills have neither;
/// - tapping a row opens the detail as a dialog: description, then scope,
///   status, version, slug, published at, owner id, path (empty fields
///   hidden, per SkillDetailField);
/// - load state: spinner while connecting/loading, an error banner above the
///   rows (rows stay), "No skills installed" with New/Import only when the
///   registry answered empty (SettingsController.skillsLoad).
///
/// Not built, deliberately: diagnostics banner (the hub sends none), the
/// remote-sync dialog and the external-agent import dialog, open-in-file-manager
/// (paths render as mono text), and a Delete action on builtin bundle skills
/// (the backend rejects it). The remote-sync BUTTON is built and gated, not
/// omitted: see skillsRemoteSyncHiddenReason.

/// Why the skills header hides remote sync, or null when it shows. The four conditions are the
/// reference's `shouldShowRemoteSyncActions` (ui/src/settings/RemoteSyncActions.tsx:38-54, present
/// through v3.15.1 and removed by v3.17.1; read at v3.15.1, not at the tip), one for
/// one: hidden on a web-remote-replayable client, hidden without a local source service, and
/// otherwise shown only for a session on an ssh or wsl target. That feature is the remote
/// workspace's skill sync, not a general one, so a phone-only client answers "no remote session" by
/// design - the button is absent for a reason that can be printed, not for a flag someone can set.
String? skillsRemoteSyncHiddenReason({
  String? remoteSessionId,
  String? remoteTargetKind,
  String? clientMode,
  bool hasLocalSourceService = true,
}) {
  if (clientMode == 'web-remote-replayable') {
    return 'this client is a remote replay surface';
  }
  if (!hasLocalSourceService) return 'this client has no local skill source';
  if (remoteSessionId == null || remoteSessionId.trim().isEmpty) {
    return 'no remote session';
  }
  if (remoteTargetKind != 'ssh' && remoteTargetKind != 'wsl') {
    return 'the session target is not ssh or wsl';
  }
  return null;
}

class SkillsSection extends StatefulWidget {
  const SkillsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<SkillsSection> createState() => _SkillsSectionState();
}

class _SkillsSectionState extends State<SkillsSection> {
  final _q = TextEditingController();
  bool _busy = false;
  String? _error;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  SettingsController get _c => widget.scope.c;

  /// Reference renderScopeLabel: workspace shows the workspace name (not
  /// known here, so the generic label), plugin shows the plugin name, user
  /// is "personal". The builtin bundle keeps its "Installed" label.
  String _scopeLabel(SkillItem item) {
    final l = widget.scope.l;
    return switch (item.scope) {
      'workspace' => l.settingsScopeWorkspace,
      _ when item.scope.startsWith('plugin') =>
        item.pluginName.isNotEmpty ? item.pluginName : l.settingsSkillsScopePlugin,
      'builtin' => l.settingsPluginSkillsInstalled,
      _ => l.settingsSkillsScopePersonal,
    };
  }

  Future<void> _toggle(SkillItem item, bool v) async {
    _c.update(
      (s) => s.skills = [
        for (final k in s.skills) k == item ? k.copyWith(enabled: v) : k,
      ],
    );
    _c.onSkillToggle?.call(item, v);
  }

  Future<void> _delete(SkillItem item) async {
    final l = widget.scope.l;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsSkillsDeleteTitle),
        content: Text(l.settingsSkillsDeleteDescription(item.name)),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l.commonCancel),
          ),
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l.commonDelete),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final hook = _c.onSkillDelete;
    if (hook == null) {
      _c.update((s) => s.skills = [for (final k in s.skills) if (k != item) k]);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final err = await hook(item);
    if (!mounted) return;
    setState(() {
      _busy = false;
      _error = err;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final all = _c.skills;
    final load = _c.skillsLoad;
    final loading = load.phase != LoadPhase.ready && load.phase != LoadPhase.error;

    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        bool matches(SkillItem i) =>
            query.isEmpty ||
            i.name.toLowerCase().contains(query) ||
            (i.description ?? '').toLowerCase().contains(query);
        final local =
            all.where((i) => !i.scope.startsWith('plugin')).where(matches).toList();
        final plugin =
            all.where((i) => i.scope.startsWith('plugin')).where(matches).toList();
        final directCount = all.where((i) => !i.scope.startsWith('plugin')).length;
        final hasRows = all.isNotEmpty;
        final showLoadBody =
            load.phase != LoadPhase.ready && (load.phase == LoadPhase.error || loading);

        Widget body;
        if (!hasRows && load.phase != LoadPhase.ready) {
          // Nothing to show yet: the load state IS the page body.
          body = SettingsLoadStateBody(load: load);
        } else if (query.isNotEmpty && local.isEmpty && plugin.isEmpty) {
          body = SettingsEmpty(
            icon: Icons.search_off,
            title: l.settingsPluginSkillsSearchEmpty,
          );
        } else {
          final hideInstalled = query.isNotEmpty && local.isEmpty;
          body = SectionStack(
            gap: 24,
            children: [
              if (!hideInstalled) _installedGroup(local, directCount, query),
              for (final g in _pluginGroups(plugin))
                SettingsResourceGroup(
                  title: g.name.isEmpty ? l.settingsSkillsGroupPlugin : g.name,
                  count: g.items.length,
                  children: [for (final i in g.items) _row(i)],
                ),
            ],
          );
        }

        return SectionStack(
          gap: 16,
          children: [
            SettingsSearchField(
              controller: _q,
              hint: l.settingsSkillsSearchPlaceholder,
              clearLabel: l.settingsSearchClear,
            ),
            if (_error != null) _errorBox(_error!),
            // Rows already on screen stay: a failed or slow refresh shows a
            // banner / thin bar above them instead of blanking the page.
            if (hasRows && showLoadBody)
              SettingsLoadStateBody(load: load, hasStaleContent: true),
            body,
          ],
        );
      },
    );
  }

  Widget _errorBox(String message) {
    final c = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      decoration: BoxDecoration(
        color: c.destructive.withValues(alpha: 0.1),
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: c.destructive.withValues(alpha: 0.3)),
      ),
      child: Text(
        message,
        style: context.typography.sm.copyWith(color: c.destructive),
      ),
    );
  }

  /// Plugin skills grouped by pluginId (unique across marketplaces); rows
  /// with no plugin identity share one fallback group.
  List<({String name, List<SkillItem> items})> _pluginGroups(
    List<SkillItem> plugin,
  ) {
    final byKey = <String, List<SkillItem>>{};
    for (final i in plugin) {
      byKey.putIfAbsent(i.pluginId, () => []).add(i);
    }
    return [
      for (final e in byKey.entries)
        (name: e.value.first.pluginName, items: e.value),
    ];
  }

  /// The "Installed" group. Its header carries the refresh / import / new
  /// actions (reference: SettingsResourceGroupHeader actions). With no
  /// direct skills at all and no search it shows the empty state with
  /// New / Import buttons.
  Widget _installedGroup(List<SkillItem> local, int directCount, String query) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final registryEmpty = directCount == 0 &&
        query.isEmpty &&
        _c.skills.isEmpty &&
        _c.skillsLoad.phase == LoadPhase.ready;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 12,
            runSpacing: 8,
            children: [
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    l.settingsPluginSkillsInstalled,
                    style: t.base.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    l.settingsResourceGroupItem(local.length),
                    style: t.base.copyWith(color: c.foregroundSubtlest),
                  ),
                ],
              ),
              SettingsResourceHeaderActions(
                onRefresh: _c.onSkillsRefresh == null || _busy
                    ? null
                    : () async {
                        setState(() => _busy = true);
                        await _c.onSkillsRefresh!();
                        if (mounted) setState(() => _busy = false);
                      },
                refreshing: _busy,
                refreshLabel: l.settingsSkillsRefresh,
                onImport: _c.onSkillImport,
                onNew: _c.onSkillCreate,
                newLabel: l.settingsSkillsCreateOpen,
              ),
              // Remote sync: shown only where the reference shows it, and only when there is a
              // dialog to open. Absent, not disabled: a button that fails on tap is the defect.
              if (skillsRemoteSyncHiddenReason(
                    remoteSessionId: _c.skillsRemoteSessionId,
                    remoteTargetKind: _c.skillsRemoteTargetKind,
                    clientMode: _c.skillsRemoteClientMode,
                    hasLocalSourceService: _c.skillsRemoteHasLocalSource,
                  ) ==
                      null &&
                  _c.onSkillsRemoteSync != null)
                SettingsPillButton(
                  label: l.settingsRemoteSyncOpen,
                  icon: Icons.sync,
                  onPressed: _c.onSkillsRemoteSync,
                ),
            ],
          ),
        ),
        const SizedBox(height: 8),
        if (local.isNotEmpty)
          ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: ColoredBox(
              color: c.surface,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (var i = 0; i < local.length; i++) ...[
                    if (i > 0) Divider(height: 1, thickness: 1, color: c.border),
                    _row(local[i]),
                  ],
                ],
              ),
            ),
          )
        else if (registryEmpty)
          SettingsEmpty(
            icon: Icons.auto_fix_high_outlined,
            title: l.settingsPluginSkillsEmptyInstalledTitle,
            body: l.settingsPluginSkillsEmptyInstalledDescription,
            action: (_c.onSkillCreate == null && _c.onSkillImport == null)
                ? null
                : Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    alignment: WrapAlignment.center,
                    children: [
                      if (_c.onSkillCreate != null)
                        SettingsPillButton(
                          label: l.settingsPluginSkillsNewSkill,
                          icon: Icons.add,
                          primary: true,
                          onPressed: _c.onSkillCreate,
                        ),
                      if (_c.onSkillImport != null)
                        SettingsPillButton(
                          label: l.settingsSkillsImportAction,
                          icon: Icons.login,
                          onPressed: _c.onSkillImport,
                        ),
                    ],
                  ),
          ),
      ],
    );
  }

  Widget _row(SkillItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    final isPlugin = item.scope.startsWith('plugin');
    return SettingsResourceRow(
      title: item.name,
      subtitle: (item.description == null || item.description!.isEmpty)
          ? l.settingsSkillsNoDescription
          : item.description,
      leading: Container(
        width: 36,
        height: 36,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: c.surface,
          borderRadius: BorderRadius.circular(10),
        ),
        child: isPlugin && item.pluginName.isNotEmpty
            ? Text(
                item.pluginName.characters.first.toUpperCase(),
                style: context.typography.sm.copyWith(
                  color: c.foreground,
                  fontWeight: FontWeight.w600,
                ),
              )
            : Icon(Icons.auto_fix_high, size: 16, color: c.foregroundSubtle),
      ),
      // Plugin-managed skills are toggled and removed by their plugin.
      trailing: isPlugin
          ? null
          : Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                SettingsSwitch(
                  value: item.enabled,
                  label: item.name,
                  onChanged: (v) => _toggle(item, v),
                ),
                if (!item.builtIn)
                  IconButton(
                    visualDensity: VisualDensity.compact,
                    tooltip: l.settingsSkillsDeleteTitle,
                    icon: Icon(
                      Icons.delete_outline,
                      size: 18,
                      color: c.foregroundSubtle,
                    ),
                    onPressed: _busy ? null : () => _delete(item),
                  ),
              ],
            ),
      onTap: () => _openDetail(item),
    );
  }

  /// Reference: the detail is a dialog (title, divider, scrolling body).
  /// Fields render only when non-empty (SkillDetailField). The reference
  /// detail has no switch or delete; both live on the row.
  void _openDetail(SkillItem item) {
    final l = widget.scope.l;
    showDialog<void>(
      context: context,
      builder: (ctx) {
        final c = ctx.colors;
        final t = ctx.typography;
        Widget field(String label, String? value, {bool mono = false}) {
          if (value == null || value.isEmpty) return const SizedBox.shrink();
          return Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  label,
                  style: t.base.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w500,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  value,
                  style: t.base.copyWith(
                    color: c.foregroundSubtle,
                    fontFamily: mono ? 'monospace' : null,
                  ),
                ),
              ],
            ),
          );
        }

        return Dialog(
          backgroundColor: c.card,
          insetPadding: const EdgeInsets.all(16),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560, maxHeight: 640),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 16, 8, 12),
                  child: Row(
                    children: [
                      Expanded(
                        child: Text(
                          item.name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: t.lg.copyWith(
                            color: c.foreground,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                      IconButton(
                        tooltip: l.commonClose,
                        icon: Icon(Icons.close, size: 18, color: c.foregroundSubtle),
                        onPressed: () => Navigator.of(ctx).pop(),
                      ),
                    ],
                  ),
                ),
                Divider(height: 1, thickness: 1, color: c.border),
                Flexible(
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.fromLTRB(16, 20, 16, 8),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        field(
                          l.settingsSkillsDetailDescription,
                          (item.description == null || item.description!.isEmpty)
                              ? l.settingsSkillsNoDescription
                              : item.description,
                        ),
                        field(l.settingsSkillsDetailScope, _scopeLabel(item)),
                        field(
                          l.settingsSkillsDetailStatus,
                          item.enabled
                              ? l.settingsSkillsDetailEnabled
                              : l.settingsSkillsDetailDisabled,
                        ),
                        field(l.settingsSkillsDetailVersion, item.version, mono: true),
                        // No Slug / Published at: the registry sends neither.
                        field(l.settingsSkillsDetailOwnerId, item.author, mono: true),
                        field(l.settingsSkillsDetailPath, item.installPath, mono: true),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
