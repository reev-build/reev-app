import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Skills page, redesigned to the z.ai reference (packages/ui/src/settings/
/// SkillsSection.tsx, adapted to mobile): description + refresh / import /
/// new-skill header actions, search, then grouped lists (reference: an
/// installed group plus one group per source) whose rows carry the wand
/// icon, name, description, enable switch and delete action. Tapping a row
/// opens the reference's detail view (description, scope, status, version,
/// slug, owner, file path; empty fields hidden, per SkillDetailField).
///
/// The page renders the live catalog from host/skill-registry/listSkills
/// (the 51-skill builtin bundle plus user/workspace skills); the app layer
/// feeds it through SettingsController.skills. Until the hub answers the
/// list is honestly empty - no placeholder rows. Connecting, loading and
/// error are distinct states (SettingsController.skillsLoad.phase) so a dead
/// route never reads as "no skills installed".
///
/// Reference flows with no REEV backend are cut and flagged: the "open path"
/// file-manager action (paths render as mono text), and the import scan.
/// Both hide behind optional controller hooks.
class SkillsSection extends StatefulWidget {
  const SkillsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<SkillsSection> createState() => _SkillsSectionState();
}

class _SkillsSectionState extends State<SkillsSection> {
  final _q = TextEditingController();
  SkillItem? _detail;
  bool _busy = false;
  String? _error;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  SettingsController get _c => widget.scope.c;

  String _scopeLabel(String scope) {
    final l = widget.scope.l;
    return switch (scope) {
      'workspace' => l.settingsScopeWorkspace,
      'plugin' => l.settingsSkillsScopePlugin,
      'builtin' => l.settingsPluginSkillsInstalled,
      _ => l.settingsScopeUser,
    };
  }

  Future<void> _toggle(SkillItem item, bool v) async {
    _c.update(
      (s) => s.skills = [
        for (final k in s.skills) k == item ? k.copyWith(enabled: v) : k,
      ],
    );
    if (_detail == item) setState(() => _detail = item.copyWith(enabled: v));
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
      setState(() => _detail = null);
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
      if (err == null) _detail = null;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final detail = _detail;
    if (detail != null) return _detailView(detail);

    final all = _c.skills;

    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        bool matches(SkillItem i) =>
            query.isEmpty ||
            i.name.toLowerCase().contains(query) ||
            (i.description ?? '').toLowerCase().contains(query);
        final installed =
            all.where((i) => i.scope == 'builtin').where(matches).toList();
        final local = all
            .where((i) => i.scope == 'user' || i.scope == 'workspace')
            .where(matches)
            .toList();
        final plugin =
            all.where((i) => i.scope == 'plugin').where(matches).toList();
        return SectionStack(
        gap: 16,
        children: [
          ResourceSectionHeader(
            description: l.settingsSkillsDescription,
            actions: SettingsResourceHeaderActions(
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
          ),
          SettingsSearchField(
            controller: _q,
            hint: l.settingsSkillsSearchPlaceholder,
            clearLabel: l.settingsSearchClear,
          ),
          if (_error != null)
            Text(
              _error!,
              style: context.typography.sm.copyWith(
                color: context.colors.destructive,
              ),
            ),
          // A failed load keeps whatever list is already shown (stale rows
          // beat a blank page) and puts the error above it with a retry.
          if (_c.skillsLoad.phase == LoadPhase.error && all.isNotEmpty)
            _errorBanner(),
          if (all.isEmpty && _c.skillsLoad.phase == LoadPhase.error)
            SettingsEmpty(
              icon: Icons.error_outline,
              title: l.rewardsLoadFailed,
              body: _c.skillsLoad.error,
              action: _retryButton(),
            )
          else if (all.isEmpty &&
              (_c.skillsLoad.phase == LoadPhase.connecting ||
                  _c.skillsLoad.phase == LoadPhase.loading))
            _loading()
          else if (all.isEmpty)
            SettingsEmpty(
              icon: Icons.auto_fix_high_outlined,
              title: l.settingsPluginSkillsEmptyInstalledTitle,
              body: l.settingsPluginSkillsEmptyInstalledDescription,
            )
          else if (installed.isEmpty && local.isEmpty && plugin.isEmpty)
            SettingsEmpty(
              icon: Icons.search_off,
              title: l.settingsPluginSkillsSearchEmpty,
            )
          else ...[
            if (installed.isNotEmpty)
              SettingsResourceGroup(
                title: l.settingsPluginSkillsInstalled,
                count: installed.length,
                children: [for (final i in installed) _row(i)],
              ),
            if (local.isNotEmpty)
              SettingsResourceGroup(
                title: l.settingsSkillsGroupLocal,
                count: local.length,
                children: [for (final i in local) _row(i)],
              ),
            if (plugin.isNotEmpty)
              SettingsResourceGroup(
                title: l.settingsSkillsGroupPlugin,
                count: plugin.length,
                children: [for (final i in plugin) _row(i)],
              ),
          ],
        ],
        );
      },
    );
  }

  Widget _retryButton() {
    final retry = _c.skillsLoad.retry;
    return SettingsPillButton(
      label: widget.scope.l.commonRetry,
      icon: Icons.refresh,
      onPressed: retry == null ? null : () => retry(),
    );
  }

  Widget _errorBanner() {
    final c = context.colors;
    return Row(
      children: [
        Icon(Icons.error_outline, size: 18, color: c.destructive),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            _c.skillsLoad.error ?? widget.scope.l.rewardsLoadFailed,
            style: context.typography.sm.copyWith(color: c.destructive),
          ),
        ),
        _retryButton(),
      ],
    );
  }

  Widget _loading() {
    final l = widget.scope.l;
    final connecting = _c.skillsLoad.phase == LoadPhase.connecting;
    return Padding(
      key: const ValueKey('skills-loading'),
      padding: const EdgeInsetsDirectional.symmetric(vertical: 32),
      child: Column(
        children: [
          const SizedBox(
            width: 20,
            height: 20,
            child: CircularProgressIndicator(strokeWidth: 2),
          ),
          const SizedBox(height: 12),
          Text(
            connecting ? l.settingsMcpPluginConnecting : l.commonLoading,
            style: context.typography.sm.copyWith(
              color: context.colors.foregroundSubtle,
            ),
          ),
        ],
      ),
    );
  }

  Widget _row(SkillItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    return SettingsResourceRow(
      title: item.name,
      subtitle: (item.description == null || item.description!.isEmpty)
          ? l.settingsSkillsNoDescription
          : item.description,
      leading: Container(
        width: 36,
        height: 36,
        decoration: BoxDecoration(
          color: c.surface,
          borderRadius: BorderRadius.circular(10),
        ),
        child: Icon(Icons.auto_fix_high, size: 16, color: c.foregroundSubtle),
      ),
      badges: [
        if (item.scope == 'workspace' || item.scope == 'user')
          SettingsScopeBadge(
            scope: item.scope == 'workspace'
                ? SettingsScope.workspace
                : SettingsScope.user,
            label: _scopeLabel(item.scope),
          ),
      ],
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          // Plugin-managed skills are toggled by their plugin, not here.
          if (item.scope != 'plugin')
            SettingsSwitch(
              value: item.enabled,
              label: item.name,
              onChanged: (v) => _toggle(item, v),
            ),
          if (!item.builtIn && item.scope != 'plugin')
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
      onTap: () => setState(() => _detail = item),
    );
  }

  /// Reference: the skill detail view. Fields render only when non-empty
  /// (SkillDetailField returns null for missing values).
  Widget _detailView(SkillItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;

    Widget field(String label, String? value, {bool mono = false}) {
      if (value == null || value.isEmpty) return const SizedBox.shrink();
      return Padding(
        padding: const EdgeInsets.only(bottom: 16),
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

    return SectionStack(
      gap: 16,
      children: [
        Row(
          children: [
            IconButton(
              tooltip: l.commonBack,
              icon: Icon(Icons.arrow_back, size: 20, color: c.foreground),
              onPressed: () => setState(() => _detail = null),
            ),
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
            if (item.scope != 'plugin')
              SettingsSwitch(
                value: item.enabled,
                label: item.name,
                onChanged: (v) => _toggle(item, v),
              ),
          ],
        ),
        Container(
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(
            color: c.card,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: c.border),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              field(
                l.settingsSkillsDetailDescription,
                (item.description == null || item.description!.isEmpty)
                    ? l.settingsSkillsNoDescription
                    : item.description,
              ),
              field(l.settingsSkillsDetailScope, _scopeLabel(item.scope)),
              field(
                l.settingsSkillsDetailStatus,
                item.enabled
                    ? l.settingsSkillsDetailEnabled
                    : l.settingsSkillsDetailDisabled,
              ),
              field(l.settingsSkillsDetailVersion, item.version, mono: true),
              // No Slug field: the registry payload carries no slug, and the
              // hub id is not one (showing it here was wrong data).
              field(l.settingsSkillsDetailOwnerId, item.author),
              field(l.settingsSkillsDetailPath, item.installPath, mono: true),
              if (_error != null)
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Text(
                    _error!,
                    style: t.sm.copyWith(color: c.destructive),
                  ),
                ),
              if (!item.builtIn && item.scope != 'plugin')
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: SettingsPillButton(
                    label: l.settingsSkillsDeleteTitle,
                    icon: Icons.delete_outline,
                    onPressed: _busy ? null : () => _delete(item),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }
}
