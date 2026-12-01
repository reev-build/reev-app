import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Port of `ModelProviderSection` + layout: description + [Refresh][Add],
/// bordered split panel (224dp nav | detail) from md, stacked below.
class ModelProviderSection extends StatefulWidget {
  const ModelProviderSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<ModelProviderSection> createState() => _ModelProviderSectionState();
}

class _ModelProviderSectionState extends State<ModelProviderSection> {
  String? _selected;
  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final providers = widget.scope.c.providers;
    final sel =
        providers.where((p) => p.id == _selected).firstOrNull ??
        providers.firstOrNull;
    Widget nav() => Padding(
      padding: EdgeInsets.zero,
      child: Column(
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
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 16,
                    ),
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
      ),
    );
    Widget detail() {
      if (sel == null) {
        return SettingsEmpty(
          icon: Icons.inventory_2_outlined,
          title: l.settingsModelProviderEmptyState,
        );
      }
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
            _field(
              context,
              l.settingsModelProviderBaseUrl,
              sel.baseUrl.isEmpty
                  ? l.settingsModelProviderBaseUrlPlaceholder
                  : sel.baseUrl,
              mono: true,
            ),
            const SizedBox(height: 12),
            _field(context, l.settingsModelProviderApiFormat, sel.apiFormat),
            const SizedBox(height: 12),
            _field(
              context,
              l.settingsModelProviderApiKey,
              sel.status == ProviderStatus.connected
                  ? '••••••••••••'
                  : l.settingsModelProviderApiKeyPlaceholder,
            ),
            const SizedBox(height: 20),
            Wrap(
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: 8,
              runSpacing: 8,
              children: [
                Text(
                  l.settingsModelProviderModels,
                  style: t.base.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w500,
                  ),
                ),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    SettingsPillButton(
                      label: l.settingsModelProviderDiscover,
                      icon: Icons.search,
                      onPressed: null,
                    ),
                    SettingsPillButton(
                      label: l.settingsModelProviderAddModel,
                      icon: Icons.add,
                      onPressed: null,
                    ),
                  ],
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
                      title: m,
                      trailing: Icon(
                        Icons.drag_indicator,
                        color: c.foregroundSubtle,
                      ),
                    ),
                ],
              ),
          ],
        ),
      );
    }

    if (providers.isEmpty) {
      return SectionStack(
        gap: 16,
        children: [
          ResourceSectionHeader(
            description: l.settingsModelProviderDescription,
            actions: SettingsResourceHeaderActions(
              onRefresh: () => widget.scope.c.update((_) {}),
              refreshLabel: l.settingsModelProviderRefresh,
              newLabel: l.settingsModelProviderAddProviderAction,
              onNew: () => widget.scope.c.update((s) {
                final n = s.providers.length + 1;
                s.providers = [
                  ...s.providers,
                  ProviderItem(
                    id: 'custom-$n',
                    name: 'Custom $n',
                    status: ProviderStatus.notConfigured,
                  ),
                ];
              }),
            ),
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
        ResourceSectionHeader(
          description: l.settingsModelProviderDescription,
          actions: SettingsResourceHeaderActions(
            onRefresh: () => widget.scope.c.update((_) {}),
            refreshLabel: l.settingsModelProviderRefresh,
            newLabel: l.settingsModelProviderAddProviderAction,
            onNew: () => widget.scope.c.update((s) {
              final n = s.providers.length + 1;
              s.providers = [
                ...s.providers,
                ProviderItem(
                  id: 'custom-$n',
                  name: 'Custom $n',
                  status: ProviderStatus.notConfigured,
                ),
              ];
            }),
          ),
        ),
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

  Widget _field(
    BuildContext context,
    String label,
    String value, {
    bool mono = false,
  }) {
    final c = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(label, style: t.base.copyWith(color: c.foregroundSubtle)),
        const SizedBox(height: 4),
        Container(
          width: double.infinity,
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          alignment: AlignmentDirectional.centerStart,
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 12),
          decoration: BoxDecoration(
            color: c.input,
            borderRadius: context.shape.lgRadius,
            border: Border.all(color: c.inputBorder),
          ),
          child: Directionality(
            textDirection: mono
                ? TextDirection.ltr
                : Directionality.of(context),
            child: Text(
              value,
              overflow: TextOverflow.ellipsis,
              style: (mono ? t.monoBase : t.base).copyWith(color: c.foreground),
            ),
          ),
        ),
      ],
    );
  }
}

/// Port of `MemorySettingsSection` (+ viewer list when memory is on).
class MemorySection extends StatefulWidget {
  const MemorySection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<MemorySection> createState() => _MemorySectionState();
}

class _MemorySectionState extends State<MemorySection> {
  final _q = TextEditingController();
  int? _open;
  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final sc = widget.scope.c;
    final c = context.colors;
    final t = context.typography;
    return SectionStack(
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsMemoryWorkspaceMemory,
              description: l.settingsMemoryDescription,
              control: switchControl(
                l.settingsMemoryWorkspaceMemory,
                sc.memoryEnabled,
                (v) => sc.update((s) => s.memoryEnabled = v),
              ),
            ),
          ],
        ),
        if (!widget.scope.env.isDesktop)
          Text(
            l.settingsMemoryViewerLocalOnly,
            style: t.base.copyWith(color: c.foregroundSubtle),
          )
        else if (!sc.memoryEnabled)
          Text(
            l.settingsMemoryViewerDisabled,
            style: t.base.copyWith(color: c.foregroundSubtle),
          )
        else
          ListenableBuilder(
            listenable: _q,
            builder: (context, _) {
              final q = _q.text.trim().toLowerCase();
              final files = [
                for (final f in sc.memoryFiles)
                  if (q.isEmpty || f.path.toLowerCase().contains(q)) f,
              ];
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: SettingsSubheading(
                          title: l.settingsMemoryViewerTitle,
                          description: l.settingsMemoryViewerDescription,
                        ),
                      ),
                      ReevButton(
                        label: l.settingsMemoryViewerRefresh,
                        variant: ReevButtonVariant.ghost,
                        icon: Icon(
                          Icons.refresh,
                          size: 16,
                          color: c.foreground,
                        ),
                        onPressed: null,
                      ),
                    ],
                  ),
                  const SizedBox(height: 12),
                  SettingsSearchField(
                    controller: _q,
                    hint: l.settingsMemoryViewerSearchPlaceholder,
                    clearLabel: l.settingsSearchClear,
                  ),
                  const SizedBox(height: 12),
                  if (sc.memoryFiles.isEmpty)
                    SettingsEmpty(
                      icon: Icons.psychology_outlined,
                      title: l.settingsMemoryViewerEmpty,
                    )
                  else if (files.isEmpty)
                    SettingsEmpty(
                      icon: Icons.search_off,
                      title: l.settingsMemoryViewerSearchEmpty,
                    )
                  else
                    SettingsResourceGroup(
                      title: l.settingsMemoryViewerFiles,
                      count: files.length,
                      children: [
                        for (var i = 0; i < files.length; i++)
                          SettingsResourceRow(
                            title: files[i].path,
                            subtitle: files[i].updatedAt,
                            trailing: Icon(
                              _open == i
                                  ? Icons.expand_less
                                  : Icons.expand_more,
                              color: c.foregroundSubtle,
                            ),
                            onTap: () =>
                                setState(() => _open = _open == i ? null : i),
                          ),
                      ],
                    ),
                  if (_open != null && _open! < files.length)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: Container(
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: c.card,
                          borderRadius: context.shape.lgRadius,
                          border: Border.all(color: c.border),
                        ),
                        child: Text(
                          files[_open!].body,
                          style: t.monoBase.copyWith(color: c.foreground),
                        ),
                      ),
                    ),
                ],
              );
            },
          ),
      ],
    );
  }
}

/// Port of `BrowserSettingsSection`.
class BrowserSection extends StatelessWidget {
  const BrowserSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final sc = scope.c;
    final c = context.colors;
    Widget actionRow(
      String title,
      String desc,
      String action, {
      bool destructive = false,
    }) => SettingsRow(
      wide: true,
      label: title,
      description: desc,
      control: ReevButton(
        label: action,
        variant: destructive
            ? ReevButtonVariant.destructive
            : ReevButtonVariant.secondary,
        onPressed: null,
      ),
    );
    return SectionStack(
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsBrowserControlTitle,
              description: l.settingsBrowserControlDescription,
              control: switchControl(
                l.settingsBrowserControlTitle,
                sc.browserControlEnabled,
                (v) => sc.update((s) => s.browserControlEnabled = v),
              ),
            ),
            actionRow(
              l.settingsBrowserImportTitle,
              l.settingsBrowserImportDescription,
              l.settingsBrowserImportAction,
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SettingsSubheading(title: l.settingsBrowserSecuritySection),
            const SizedBox(height: 12),
            SettingsGroupCard(
              children: [
                SettingsRow(
                  label: l.settingsEmbeddedBrowserAllowInsecureCertificates,
                  description: l
                      .settingsEmbeddedBrowserAllowInsecureCertificatesDescription,
                  control: switchControl(
                    l.settingsEmbeddedBrowserAllowInsecureCertificates,
                    sc.allowInsecureCerts,
                    (v) => sc.update((s) => s.allowInsecureCerts = v),
                  ),
                ),
              ],
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SettingsSubheading(title: l.settingsBrowserDataSection),
            const SizedBox(height: 12),
            if (!scope.env.isDesktop)
              Text(
                l.settingsBrowserDesktopOnly,
                style: context.typography.base.copyWith(
                  color: c.foregroundSubtle,
                ),
              )
            else
              SettingsGroupCard(
                children: [
                  actionRow(
                    l.settingsBrowserClearCacheTitle,
                    l.settingsBrowserClearCacheDescription,
                    l.settingsBrowserClearCacheAction,
                  ),
                  actionRow(
                    l.settingsBrowserClearAllTitle,
                    l.settingsBrowserClearAllDescription,
                    l.settingsBrowserClearAllAction,
                    destructive: true,
                  ),
                ],
              ),
          ],
        ),
      ],
    );
  }
}

/// Port of `ComputerUseSection`.
class ComputerUseSection extends StatelessWidget {
  const ComputerUseSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final sc = scope.c;
    if (!scope.env.isDesktop) {
      return SettingsEmpty(
        icon: Icons.desktop_access_disabled_outlined,
        title: l.settingsComputerUseUnsupportedTitle,
      );
    }
    Widget perm(String name, String purpose, bool granted) =>
        SettingsResourceRow(
          title: name,
          subtitle: purpose,
          trailing: Flexible(
            child: SettingsStatusBadge(
              tone: granted ? SettingsTone.green : SettingsTone.amber,
              label: granted
                  ? l.cuaPermissionStatusGranted
                  : l.cuaPermissionStatusMissing,
            ),
          ),
        );
    return SectionStack(
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsComputerUseToggleLabel,
              description: l.settingsComputerUseToggleDescription,
              control: switchControl(
                l.settingsComputerUseToggleLabel,
                sc.computerUseEnabled,
                (v) => sc.update((s) => s.computerUseEnabled = v),
              ),
            ),
            SettingsRow(
              label: l.settingsComputerUseComposerEntryLabel,
              control: switchControl(
                l.settingsComputerUseComposerEntryLabel,
                sc.computerUseComposerEntry,
                (v) => sc.update((s) => s.computerUseComposerEntry = v),
              ),
            ),
          ],
        ),
        if (sc.computerUseEnabled && scope.env.isMac)
          SettingsResourceGroup(
            title: l.cuaPermissionStatusUnknown,
            count: 2,
            children: [
              perm(
                l.cuaPermissionPermAccessibility,
                l.cuaPermissionPermAccessibilityPurpose,
                true,
              ),
              perm(
                l.cuaPermissionPermScreenRecording,
                l.cuaPermissionPermScreenRecordingPurpose,
                false,
              ),
            ],
          ),
      ],
    );
  }
}

/// Port of `ShortcutSettingsSection`: search, table (Command/Keybinding/Scope).
class ShortcutsSection extends StatefulWidget {
  const ShortcutsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<ShortcutsSection> createState() => _ShortcutsSectionState();
}

class _ShortcutsSectionState extends State<ShortcutsSection> {
  final _q = TextEditingController();
  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final q = _q.text.trim().toLowerCase();
        final rows = [
          for (final s in widget.scope.c.shortcuts)
            if (q.isEmpty ||
                s.command.toLowerCase().contains(q) ||
                s.binding.toLowerCase().contains(q))
              s,
        ];
        return SectionStack(
          gap: 16,
          children: [
            Row(
              children: [
                Expanded(
                  child: SettingsSearchField(
                    controller: _q,
                    hint: l.settingsShortcutsSearchPlaceholder,
                    clearLabel: l.settingsSearchClear,
                  ),
                ),
                const SizedBox(width: 12),
                ReevButton(
                  label: l.settingsShortcutsResetAll,
                  variant: ReevButtonVariant.ghost,
                  onPressed: null,
                ),
              ],
            ),
            if (rows.isEmpty)
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.settingsShortcutsSearchEmpty,
              )
            else
              SettingsGroupCard(
                children: [
                  for (final r in rows)
                    Padding(
                      padding: const EdgeInsetsDirectional.symmetric(
                        horizontal: 16,
                        vertical: 12,
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(
                              r.command,
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: FontWeight.w500,
                              ),
                            ),
                          ),
                          Directionality(
                            textDirection: TextDirection.ltr,
                            child: Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 8,
                                vertical: 4,
                              ),
                              decoration: BoxDecoration(
                                color: c.surface,
                                borderRadius: context.shape.mdRadius,
                                border: Border.all(color: c.border),
                              ),
                              child: Text(
                                r.binding,
                                style: t.monoBase.copyWith(color: c.foreground),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                ],
              ),
          ],
        );
      },
    );
  }
}

/// Port of `UsageStatsSection` (app usage tab): stat cards, trend bars, heatmap-lite.
class UsageSection extends StatefulWidget {
  const UsageSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<UsageSection> createState() => _UsageSectionState();
}

class _UsageSectionState extends State<UsageSection> {
  String _tab = 'app';
  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final u = widget.scope.c.usage;
    final c = context.colors;
    final t = context.typography;
    String fmt(int n) => formatCount(n);
    Widget stat(String label, String value) => Expanded(
      child: Container(
        padding: const EdgeInsets.all(16),
        decoration: BoxDecoration(
          color: c.card,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: c.border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(label, style: t.sm.copyWith(color: c.foregroundSubtle)),
            const SizedBox(height: 4),
            Text(
              value,
              style: t.xl.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
      ),
    );
    return SectionStack(
      gap: 16,
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: SettingsSegmentedTabs<String>(
            items: [
              (value: 'app', label: l.settingsUsageTabAppUsage),
              (value: 'plan', label: l.settingsUsageTabCodingPlan),
            ],
            value: _tab,
            onChanged: (v) => setState(() => _tab = v),
          ),
        ),
        if (u == null || _tab == 'plan')
          SettingsEmpty(
            icon: Icons.bar_chart,
            title: l.settingsUsageEmptyTitle,
            body: l.settingsUsageEmptyDescription,
          )
        else ...[
          LayoutBuilder(
            builder: (context, box) {
              final cards = [
                stat(l.settingsUsageLifetimeTotalTokens, fmt(u.totalTokens)),
                stat(l.settingsUsageLifetimePeakTokens, fmt(u.peakTokens)),
                stat(l.settingsUsageCurrentStreak, '${u.currentStreak}'),
                stat(l.settingsUsageLongestStreak, '${u.longestStreak}'),
                stat(
                  l.settingsUsageCacheHitRate,
                  '${(u.cacheHitRate * 100).round()}%',
                ),
              ];
              if (box.maxWidth >= 600) {
                return Column(
                  children: [
                    Row(
                      children: [
                        for (var i = 0; i < 3; i++) ...[
                          if (i > 0) const SizedBox(width: 12),
                          cards[i],
                        ],
                      ],
                    ),
                    const SizedBox(height: 12),
                    Row(
                      children: [
                        for (var i = 3; i < 5; i++) ...[
                          if (i > 3) const SizedBox(width: 12),
                          cards[i],
                        ],
                        const SizedBox(width: 12),
                        const Spacer(),
                      ],
                    ),
                  ],
                );
              }
              return Column(
                children: [
                  for (var i = 0; i < cards.length; i++) ...[
                    if (i > 0) const SizedBox(height: 12),
                    Row(children: [cards[i]]),
                  ],
                ],
              );
            },
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SettingsSubheading(title: l.settingsUsageTrendsTitle),
              const SizedBox(height: 12),
              Semantics(
                label: l.settingsUsageDailyChartTitle,
                image: true,
                child: Container(
                  height: 140,
                  padding: const EdgeInsets.all(16),
                  decoration: BoxDecoration(
                    color: c.card,
                    borderRadius: context.shape.xlRadius,
                    border: Border.all(color: c.border),
                  ),
                  child: Directionality(
                    // Time axis stays oldest -> newest in reading direction.
                    textDirection: Directionality.of(context),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        for (final d in u.daily)
                          Expanded(
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 2,
                              ),
                              child: FractionallySizedBox(
                                heightFactor: (d / 90).clamp(0.03, 1.0),
                                child: DecoratedBox(
                                  decoration: BoxDecoration(
                                    color: c.primary,
                                    borderRadius: BorderRadius.circular(3),
                                  ),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ],
          ),
        ],
      ],
    );
  }
}

/// Port of archives section: auto-archive card + archived list.
class ArchivesSection extends StatelessWidget {
  const ArchivesSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final sc = scope.c;
    String archiveOpt(int d) => switch (d) {
      3 => l.settingsTaskAutoArchiveDaysOption3,
      7 => l.settingsTaskAutoArchiveDaysOption7,
      14 => l.settingsTaskAutoArchiveDaysOption14,
      _ => l.settingsTaskAutoArchiveDaysOption30,
    };
    String deleteOpt(int? d) => switch (d) {
      null => l.settingsTaskAutoDeleteDaysOptionNever,
      7 => l.settingsTaskAutoDeleteDaysOption7,
      30 => l.settingsTaskAutoDeleteDaysOption30,
      90 => l.settingsTaskAutoDeleteDaysOption90,
      _ => l.settingsTaskAutoDeleteDaysOption365,
    };
    return SectionStack(
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              wide: true,
              label: l.settingsTaskAutoArchive,
              description: l.settingsTaskAutoArchiveDescription,
              control: switchControl(
                l.settingsTaskAutoArchive,
                sc.taskAutoArchive,
                (v) => sc.update((s) => s.taskAutoArchive = v),
              ),
            ),
            SettingsRow(
              wide: true,
              label: l.settingsTaskAutoArchiveDays,
              description: l.settingsTaskAutoArchiveDaysDescription,
              control: SettingsSelect<int>(
                semanticLabel: l.settingsTaskAutoArchiveDays,
                value: sc.taskAutoArchiveDays,
                options: [
                  for (final d in const [3, 7, 14, 30])
                    (value: d, label: archiveOpt(d)),
                ],
                onChanged: (v) => sc.update((s) => s.taskAutoArchiveDays = v),
              ),
            ),
            SettingsRow(
              wide: true,
              label: l.settingsTaskAutoDeleteDays,
              description: l.settingsTaskAutoDeleteDaysDescription,
              control: SettingsSelect<int>(
                semanticLabel: l.settingsTaskAutoDeleteDays,
                // 0 stands for "never" (null in the model); matches the source's "never" value.
                value: sc.taskAutoDeleteDays ?? 0,
                options: [
                  for (final d in const [0, 7, 30, 90, 365])
                    (value: d, label: deleteOpt(d == 0 ? null : d)),
                ],
                onChanged: (v) =>
                    sc.update((s) => s.taskAutoDeleteDays = v == 0 ? null : v),
              ),
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(child: SettingsSubheading(title: l.archivesTitle)),
                if (sc.archived.isNotEmpty)
                  ReevButton(
                    label: l.archivesUnarchiveAll,
                    variant: ReevButtonVariant.ghost,
                    onPressed: null,
                  ),
              ],
            ),
            const SizedBox(height: 12),
            if (sc.archived.isEmpty)
              SettingsEmpty(
                icon: Icons.archive_outlined,
                title: l.archivesEmpty,
              )
            else
              SettingsResourceGroup(
                title: l.archivesUnclassified,
                count: sc.archived.length,
                children: [
                  for (final a in sc.archived)
                    SettingsResourceRow(
                      title: a.title,
                      subtitle: a.archivedAt,
                      trailing: ReevMenu<String>(
                        tooltip: l.commonMore,
                        icon: Icons.more_horiz,
                        items: [
                          ReevMenuItem(
                            value: 'unarchive',
                            label: l.archivesUnarchive,
                            icon: Icons.unarchive_outlined,
                          ),
                          ReevMenuItem(
                            value: 'delete',
                            label: l.archivesDelete,
                            icon: Icons.delete_outline,
                            destructive: true,
                          ),
                        ],
                        onSelected: (_) {},
                      ),
                    ),
                ],
              ),
          ],
        ),
      ],
    );
  }
}

/// Remote devices (desktop only). Strings are in the deferred phase2 set, so
/// this renders the title + fallback until those keys are translated.
class RemoteDevicesSection extends StatelessWidget {
  const RemoteDevicesSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) => SettingsEmpty(
    icon: Icons.storage_outlined,
    title: scope.l.settingsRemoteDevicesTitle,
  );
}
