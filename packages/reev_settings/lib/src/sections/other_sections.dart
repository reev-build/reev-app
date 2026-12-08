import 'package:flutter/foundation.dart'
    show defaultTargetPlatform, TargetPlatform;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'budget_section.dart';
import 'common.dart';

export 'model_provider_section.dart';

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
                (v) {
                  sc.update((s) => s.memoryEnabled = v);
                  sc.onMemoryEnabledChanged?.call(v);
                },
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
                      // No hub memory channel exists yet: without a
                      // refresh hook the button is hidden, not dead.
                      if (sc.onMemoryRefresh != null)
                        ReevButton(
                          label: l.settingsMemoryViewerRefresh,
                          variant: ReevButtonVariant.ghost,
                          icon: Icon(
                            Icons.refresh,
                            size: 16,
                            color: c.foreground,
                          ),
                          onPressed: () => sc.onMemoryRefresh!(),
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
      Future<String?> Function()? onPressed,
    }) => SettingsRow(
      wide: true,
      label: title,
      description: desc,
      control: ReevButton(
        label: action,
        variant: destructive
            ? ReevButtonVariant.destructive
            : ReevButtonVariant.secondary,
        onPressed: onPressed == null ? null : () => onPressed(),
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
                // Reference BrowserSettingsSection: toggles the browser-use
                // plugin; a failure restores the previous value.
                (v) async {
                  sc.update((s) => s.browserControlEnabled = v);
                  final err = await sc.onBrowserControlChanged?.call(v);
                  if (err != null) {
                    sc.update((s) => s.browserControlEnabled = !v);
                  }
                },
              ),
            ),
            // Reference BrowserSettingsSection: this row is present on every
            // platform and its action is disabled wherever the native import
            // is unavailable (operationDisabled = !nativeActionsAvailable,
            // which is desktop-only). Present-but-disabled, not hidden: the
            // row explains what the feature is and cannot be tapped.
            actionRow(
              l.settingsBrowserImportTitle,
              l.settingsBrowserImportDescription,
              l.settingsBrowserImportAction,
              onPressed: scope.env.isDesktop ? sc.onBrowserImport : null,
            ),
          ],
        ),
        // Certificate policy is configurable only where the built-in browser
        // is the desktop one: the reference renders this group only when
        // isDesktop, and our Android WebView host has no SslError override at
        // all, so a switch there would persist a value nothing reads.
        if (scope.env.isDesktop)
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
                      (v) {
                        sc.update((s) => s.allowInsecureCerts = v);
                        sc.onAllowInsecureCertsChanged?.call(v);
                      },
                    ),
                  ),
                ],
              ),
            ],
          ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // The hub has no browser-data commands yet (BE channel pending),
            // so on a desktop with nothing wired the whole group stays
            // hidden rather than a heading over an empty body.
            if (!scope.env.isDesktop ||
                sc.onBrowserClearCache != null ||
                sc.onBrowserClearAll != null) ...[
              SettingsSubheading(title: l.settingsBrowserDataSection),
              const SizedBox(height: 12),
            ],
            if (!scope.env.isDesktop)
              Text(
                l.settingsBrowserDesktopOnly,
                style: context.typography.base.copyWith(
                  color: c.foregroundSubtle,
                ),
              )
            else if (sc.onBrowserClearCache != null ||
                sc.onBrowserClearAll != null)
              SettingsGroupCard(
                children: [
                  if (sc.onBrowserClearCache != null)
                    actionRow(
                      l.settingsBrowserClearCacheTitle,
                      l.settingsBrowserClearCacheDescription,
                      l.settingsBrowserClearCacheAction,
                      onPressed: sc.onBrowserClearCache,
                    ),
                  if (sc.onBrowserClearAll != null)
                    actionRow(
                      l.settingsBrowserClearAllTitle,
                      l.settingsBrowserClearAllDescription,
                      l.settingsBrowserClearAllAction,
                      destructive: true,
                      onPressed: sc.onBrowserClearAll,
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
    Widget perm(CuaPermissionItem p) => SettingsResourceRow(
      title: p.name,
      subtitle: p.purpose,
      // No Flexible wrapper: SettingsResourceRow places trailing under an
      // Align (not a Flex), so a Flexible here throws. The badge sizes
      // itself and its own label ellipsis handles long text.
      trailing: SettingsStatusBadge(
        tone: p.granted == null
            ? SettingsTone.muted
            : p.granted!
            ? SettingsTone.green
            : SettingsTone.amber,
        label: p.granted == null
            ? l.cuaPermissionStatusUnknown
            : p.granted!
            ? l.cuaPermissionStatusGranted
            : l.cuaPermissionStatusMissing,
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
                // Reference ComputerUseSection: toggles the zcode-cua
                // plugin; a failure restores the previous value.
                (v) async {
                  sc.update((s) => s.computerUseEnabled = v);
                  final err = await sc.onComputerUseChanged?.call(v);
                  if (err != null) {
                    sc.update((s) => s.computerUseEnabled = !v);
                  }
                },
              ),
            ),
            SettingsRow(
              label: l.settingsComputerUseComposerEntryLabel,
              control: SettingsSwitch(
                label: l.settingsComputerUseComposerEntryLabel,
                value: sc.computerUseComposerEntry,
                // Disabled while the master switch is off (SettingsSwitch
                // takes a nullable onChanged; switchControl does not).
                onChanged: sc.computerUseEnabled
                    ? (v) {
                        sc.update((s) => s.computerUseComposerEntry = v);
                        sc.onComputerUseComposerEntryChanged?.call(v);
                      }
                    : null,
              ),
            ),
          ],
        ),
        // Permissions render only from the live probe result; nothing is
        // hardcoded and the group stays hidden until a probe lands.
        if (sc.computerUseEnabled &&
            scope.env.isMac &&
            sc.cuaPermissions.isNotEmpty)
          SettingsResourceGroup(
            title: l.cuaPermissionStatusUnknown,
            count: sc.cuaPermissions.length,
            children: [for (final p in sc.cuaPermissions) perm(p)],
          ),
      ],
    );
  }
}

/// Display form of one stored binding: `CmdOrCtrl` renders as `Cmd` on
/// Apple platforms and `Ctrl` everywhere else (the raw token must never
/// reach the table).
String shortcutBindingLabel(String binding) {
  const apple = {TargetPlatform.macOS, TargetPlatform.iOS};
  final mod = apple.contains(defaultTargetPlatform) ? 'Cmd' : 'Ctrl';
  return binding.replaceAll('CmdOrCtrl', mod);
}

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
        // Real bindings only. This used to fall back to a hardcoded
        // reference table when the controller had none, so the page showed a
        // full, plausible list of keys that do not exist in this build.
        final source = widget.scope.c.shortcuts;
        final rows = [
          for (final s in source)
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
                // "Reset all to defaults" is not rendered: the controller has
                // no reset hook, so the button could only ever be a
                // permanently disabled control over a table that is now real.
                // It comes back with the editor, behind its confirm.
              ],
            ),
            if (source.isEmpty)
              // Nothing configured: say so instead of inventing a table.
              SettingsEmpty(
                icon: Icons.keyboard_outlined,
                title: l.settingsShortcutsEmpty,
              )
            else if (rows.isEmpty)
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

/// Port of `UsageStatsSection` (34 lines) and the `usage-stats/AppUsagePanel`
/// it renders (233 lines): lifetime strip, activity chart with range tabs,
/// model shares, and the store's own top-session reasons.
///
/// Every figure is read from the on-device usage store
/// (`host/usage/summary`, day + model groupings). The store records no
/// message count, session count, hour bucket, wall-clock duration or longest
/// session, so those five slots render `--` instead of a guess, and the page
/// says in words that its totals are session-derived.
class UsageSection extends StatefulWidget {
  const UsageSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<UsageSection> createState() => _UsageSectionState();
}

class _UsageSectionState extends State<UsageSection> {
  /// Chart window in days; 0 keeps every recorded day.
  int _rangeDays = 0;

  @override
  Widget build(BuildContext context) {
    final scope = widget.scope;
    final l = scope.l;
    final u = scope.c.usage;
    final c = context.colors;
    final t = context.typography;
    String fmt(int n) => formatCount(n);
    // The store records no such figure: a slot with no data looks like one.
    const dash = '--';

    Widget stat(
      String label,
      String value, {
      String? note,
      Key? valueKey,
      bool muted = false,
    }) => Container(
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
            key: valueKey,
            style: t.xl.copyWith(
              color: muted ? c.foregroundSubtle : c.foreground,
              fontWeight: FontWeight.w600,
            ),
          ),
          if (note != null)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Text(note, style: t.sm.copyWith(color: c.foregroundSubtle)),
            ),
        ],
      ),
    );

    // Equal card widths on every row: a short last row keeps the column
    // rhythm instead of stretching two cards across three columns.
    Widget grid(List<Widget> items) => LayoutBuilder(
      builder: (context, box) {
        const gap = 12.0;
        final perRow = box.maxWidth >= 900
            ? 4
            : (box.maxWidth >= 600 ? 3 : 1);
        final w = perRow == 1
            ? box.maxWidth
            : (box.maxWidth - gap * (perRow - 1)) / perRow;
        return Wrap(
          spacing: gap,
          runSpacing: gap,
          children: [
            for (final item in items) SizedBox(width: w, child: item),
          ],
        );
      },
    );

    Widget note(String text, {Key? key}) => Padding(
      key: key,
      padding: const EdgeInsetsDirectional.only(top: 8),
      child: Text(text, style: t.sm.copyWith(color: c.foregroundSubtle)),
    );

    // Cost is approximate when the store flagged it estimated or could not
    // price some calls; no cost field shows a dash.
    final approx = u != null && (u.costEstimated || u.unpricedCalls > 0);

    return SectionStack(
      gap: 16,
      children: [
        if (scope.c.usageLoad.phase != LoadPhase.ready)
          SettingsLoadStateBody(load: scope.c.usageLoad)
        else if (u == null)
          SettingsEmpty(
            icon: Icons.bar_chart,
            title: l.settingsUsageEmptyTitle,
            body: l.settingsUsageEmptyDescription,
          )
        else ...[
          Text(
            l.settingsUsageDescription,
            style: t.base.copyWith(color: c.foregroundSubtle, height: 1.5),
          ),
          // Lifetime strip: the reference's five items. Longest session has
          // no source in the store, so it is a dash, not a zero.
          grid([
            stat(
              l.settingsUsageLifetimeTotalTokens,
              fmt(u.totalTokens),
              valueKey: const ValueKey('usage-total-tokens'),
            ),
            stat(l.settingsUsageLifetimePeakTokens, fmt(u.peakTokens)),
            stat(
              l.settingsUsageLongestSession,
              dash,
              muted: true,
              valueKey: const ValueKey('usage-longest-session'),
            ),
            stat(
              l.settingsUsageCurrentStreak,
              '${u.currentStreak}',
            ),
            stat(l.settingsUsageLongestStreak, '${u.longestStreak}'),
          ]),
          note(l.settingsUsageSectionDescription),
          // Recorded counts, then the five the store cannot answer.
          grid([
            stat(l.settingsUsageCalls, fmt(u.calls)),
            stat(l.settingsUsageActiveDays, '${u.activeDays}'),
            stat(
              l.settingsUsageSessions,
              dash,
              muted: true,
              valueKey: const ValueKey('usage-sessions'),
            ),
            stat(
              l.settingsUsageMessages,
              dash,
              muted: true,
              valueKey: const ValueKey('usage-messages'),
            ),
            stat(
              l.settingsUsagePeakHour,
              dash,
              muted: true,
              valueKey: const ValueKey('usage-peak-hour'),
            ),
            stat(
              l.settingsUsageCacheHitRate,
              u.cacheHitRate == null
                  ? dash
                  : percentRun((u.cacheHitRate! * 100).round()),
            ),
            stat(
              approx
                  ? l.settingsBudgetCostEstimatedLabel
                  : l.settingsBudgetCostLabel,
              u.costUsd == null
                  ? '-'
                  : '${approx ? '~' : ''}${formatUsd(u.costUsd!)}',
              valueKey: const ValueKey('usage-cost'),
              note: u.unpricedCalls > 0
                  ? l.settingsBudgetCostUnpriced(u.unpricedCalls)
                  : null,
            ),
          ]),
          // Activity: the range tabs scope this chart only. The strip above
          // and the model shares below are all-time, because the store
          // groups by one dimension at a time and the strip is lifetime.
          Container(
            key: const ValueKey('usage-activity-card'),
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: c.card,
              borderRadius: context.shape.xlRadius,
              border: Border.all(color: c.border),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  l.settingsUsageTrendsTitle,
                  style: t.lg.copyWith(
                    color: c.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 8),
                // The range control sits under the title rather than beside
                // it: three pills plus a label do not fit a 390px row.
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: Text(
                    l.settingsUsageAppUsageRangeTitle,
                    style: t.sm.copyWith(color: c.foregroundSubtle),
                  ),
                ),
                const SizedBox(height: 6),
                SettingsSegmentedTabs<int>(
                  items: [
                    (value: 7, label: l.settingsUsageRange7d),
                    (value: 30, label: l.settingsUsageRange30d),
                    (value: 0, label: l.settingsUsageRangeAll),
                  ],
                  value: _rangeDays,
                  onChanged: (v) => setState(() => _rangeDays = v),
                ),
                const SizedBox(height: 12),
                () {
                  final shown = _rangeDays > 0 && u.daily.length > _rangeDays
                      ? u.daily.sublist(u.daily.length - _rangeDays)
                      : u.daily;
                  final peak = shown.fold<int>(0, (m, v) => v > m ? v : m);
                  return Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              l.settingsUsageDailyChartDescription(shown.length),
                              style: t.sm.copyWith(color: c.foregroundSubtle),
                            ),
                          ),
                          Text(
                            '${l.settingsUsageDailyChartMax} ${fmt(peak)}',
                            style: t.sm.copyWith(color: c.foregroundSubtle),
                          ),
                        ],
                      ),
                      const SizedBox(height: 8),
                      Semantics(
                        label: l.settingsUsageDailyChartTitle,
                        image: true,
                        child: SizedBox(
                          height: 140,
                          child: Directionality(
                            // Time axis stays oldest -> newest in reading direction.
                            textDirection: Directionality.of(context),
                            child: Row(
                              crossAxisAlignment: CrossAxisAlignment.end,
                              children: [
                                for (var i = 0; i < shown.length; i++)
                                  Expanded(
                                    child: Padding(
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 2,
                                      ),
                                      // Slot-width bars with a cap: a short series
                                      // (first day of use) must not paint one
                                      // full-width block.
                                      child: Align(
                                        alignment: Alignment.bottomCenter,
                                        child: ConstrainedBox(
                                          constraints: const BoxConstraints(
                                            maxWidth: 28,
                                          ),
                                          child: FractionallySizedBox(
                                            key: ValueKey('usage-bar-$i'),
                                            widthFactor: 1,
                                            heightFactor: peak > 0
                                                ? (shown[i] / peak).clamp(0.03, 1.0)
                                                : 0.03,
                                            child: DecoratedBox(
                                              decoration: BoxDecoration(
                                                color: c.primary,
                                                borderRadius:
                                                    BorderRadius.circular(3),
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
                        ),
                      ),
                    ],
                  );
                }(),
              ],
            ),
          ),
          // Model shares: real per-model totals from the store's own
          // groupBy "model" pass.
          if (u.models.isNotEmpty)
            Container(
              key: const ValueKey('usage-model-card'),
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: c.card,
                borderRadius: context.shape.xlRadius,
                border: Border.all(color: c.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l.settingsUsageModelUsageTitle,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    l.settingsUsageModelChartDescription(
                      u.models.first.label(l.settingsUsageUnknownModel),
                      percentRun((u.models.first.share * 100).round()),
                    ),
                    style: t.sm.copyWith(color: c.foregroundSubtle),
                  ),
                  const SizedBox(height: 12),
                  for (var i = 0; i < u.models.length; i++) ...[
                    if (i > 0) const SizedBox(height: 10),
                    Column(
                      key: ValueKey('usage-model-row-$i'),
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                u.models[i].label(l.settingsUsageUnknownModel),
                                style: t.base.copyWith(color: c.foreground),
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                            Text(
                              '${fmt(u.models[i].tokens)} ${l.settingsUsageTokenUnit}',
                              style: t.sm.copyWith(color: c.foreground),
                            ),
                            const SizedBox(width: 8),
                            Text(
                              percentRun((u.models[i].share * 100).round()),
                              style: t.sm.copyWith(color: c.foregroundSubtle),
                            ),
                          ],
                        ),
                        const SizedBox(height: 4),
                        ClipRRect(
                          borderRadius: BorderRadius.circular(3),
                          child: LinearProgressIndicator(
                            value: u.models[i].share.clamp(0.0, 1.0),
                            minHeight: 6,
                            backgroundColor: c.surface,
                          ),
                        ),
                      ],
                    ),
                  ],
                  if (u.otherModels != null) ...[
                    const SizedBox(height: 10),
                    Row(
                      key: const ValueKey('usage-model-other'),
                      children: [
                        Expanded(
                          child: Text(
                            l.settingsUsageModelChartOther,
                            style: t.base.copyWith(color: c.foreground),
                          ),
                        ),
                        Text(
                          '${fmt(u.otherModels!.tokens)} ${l.settingsUsageTokenUnit}',
                          style: t.sm.copyWith(color: c.foreground),
                        ),
                        const SizedBox(width: 8),
                        Text(
                          percentRun((u.otherModels!.share * 100).round()),
                          style: t.sm.copyWith(color: c.foregroundSubtle),
                        ),
                      ],
                    ),
                  ],
                  note(
                    '${l.settingsUsageFavoriteModel}: '
                    '${u.models.first.label(l.settingsUsageUnknownModel)} · '
                    '${l.settingsUsageFavoriteModelShare(percentRun((u.models.first.share * 100).round()))}',
                    key: const ValueKey('usage-favorite-model'),
                  ),
                ],
              ),
            ),
          // The store's own ranked sessions, with its reasons. The reasons
          // arrive as fixed English strings from usage.rs; the three known
          // ones are translated, anything else shows as the store sent it.
          if (u.topSessions.isNotEmpty)
            Container(
              key: const ValueKey('usage-top-sessions-card'),
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: c.card,
                borderRadius: context.shape.xlRadius,
                border: Border.all(color: c.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l.settingsUsageTopSessionsTitle,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 12),
                  for (var i = 0; i < u.topSessions.length; i++) ...[
                    if (i > 0) const SizedBox(height: 10),
                    Column(
                      key: ValueKey('usage-top-session-$i'),
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                u.topSessions[i].sessionId,
                                style: t.sm.copyWith(color: c.foreground),
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                            Text(
                              u.topSessions[i].costUsd == null
                                  ? dash
                                  : formatUsd(u.topSessions[i].costUsd!),
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            const SizedBox(width: 8),
                            Text(
                              '${fmt(u.topSessions[i].tokens)} ${l.settingsUsageTokenUnit}',
                              style: t.sm.copyWith(color: c.foregroundSubtle),
                            ),
                          ],
                        ),
                        const SizedBox(height: 4),
                        Wrap(
                          spacing: 6,
                          runSpacing: 6,
                          children: [
                            for (final w in u.topSessions[i].why)
                              SettingsBadge(_whyText(l, w)),
                          ],
                        ),
                      ],
                    ),
                  ],
                ],
              ),
            ),
          note(l.settingsUsageEstimationHint),
          note(
            l.settingsUsageRetentionNote,
            key: const ValueKey('usage-retention-note'),
          ),
          if (scope.c.usageLoad.retry != null)
            Row(
              children: [
                SettingsPillButton(
                  label: l.settingsUsageRefresh,
                  onPressed: () => scope.c.usageLoad.retry!(),
                ),
              ],
            ),
        ],
        if (scope.c.onBudgetSet != null || scope.c.budget != null)
          BudgetSection(scope: scope),
      ],
    );
  }

  /// The store's reason strings (`usage.rs`, topSessions[].why) are fixed
  /// English. The three it can emit today are translated; a new one shows as
  /// the store sent it rather than vanishing.
  String _whyText(ReevL10n l, String why) => switch (why) {
    'low cache hit rate' => l.settingsUsageWhyLowCacheHit,
    'retry or error loops' => l.settingsUsageWhyRetryLoops,
    'very large prompts (big tool outputs?)' => l.settingsUsageWhyLargePrompts,
    _ => why,
  };
}

/// Port of archives section: auto-archive card + archived list.
///
/// The reference archives page has a search over the archived sessions: its
/// string catalog carries archives.search, archives.clearSearch and
/// archives.noResults (packages/reev_l10n/tool/key-map.json). Those keys were
/// translated here but nothing rendered them until now.
class ArchivesSection extends StatefulWidget {
  const ArchivesSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<ArchivesSection> createState() => _ArchivesSectionState();
}

class _ArchivesSectionState extends State<ArchivesSection> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  /// Case-insensitive match over the session title, which is what the row
  /// shows and what the reference searches.
  List<ArchivedSession> _visible(List<ArchivedSession> all) {
    final q = _q.text.trim().toLowerCase();
    if (q.isEmpty) return all;
    return [
      for (final a in all)
        if (a.title.toLowerCase().contains(q)) a,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final scope = widget.scope;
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
                    onPressed: sc.onUnarchiveAll == null
                        ? null
                        : () => sc.onUnarchiveAll!(),
                  ),
              ],
            ),
            if (sc.archived.isNotEmpty) ...[
              const SizedBox(height: 8),
              SettingsSearchField(
                controller: _q,
                hint: l.archivesSearch,
                clearLabel: l.archivesClearSearch,
                onChanged: (_) => setState(() {}),
              ),
            ],
            const SizedBox(height: 12),
            if (sc.archived.isEmpty)
              SettingsEmpty(
                icon: Icons.archive_outlined,
                title: l.archivesEmpty,
              )
            else if (_visible(sc.archived).isEmpty)
              // A search that matches nothing is not the same as an empty
              // archive: say which one it is.
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.archivesNoResults,
              )
            else
              SettingsResourceGroup(
                title: l.archivesUnclassified,
                count: _visible(sc.archived).length,
                children: [
                  for (final a in _visible(sc.archived))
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
                          // Offered only when the app has a route for it: a
                          // destructive item that does nothing reads as done.
                          if (sc.onArchivedDelete != null)
                            ReevMenuItem(
                              value: 'delete',
                              label: l.archivesDelete,
                              icon: Icons.delete_outline,
                              destructive: true,
                            ),
                        ],
                        onSelected: (v) async {
                          if (v == 'unarchive') {
                            sc.onUnarchive?.call(a.id);
                            return;
                          }
                          if (v != 'delete') return;
                          // A purge cannot be undone, and this one is a tap
                          // away in a list: ask first, with the row's own
                          // title, and let Cancel be the default answer.
                          final ok = await showDialog<bool>(
                            context: context,
                            builder: (ctx) => AlertDialog(
                              title: Text(l.archivesDelete),
                              content: Text(
                                a.title,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                              ),
                              actions: [
                                TextButton(
                                  onPressed: () =>
                                      Navigator.of(ctx).pop(false),
                                  child: Text(l.commonCancel),
                                ),
                                TextButton(
                                  onPressed: () => Navigator.of(ctx).pop(true),
                                  child: Text(l.commonDelete),
                                ),
                              ],
                            ),
                          );
                          if (ok != true || !mounted) return;
                          final err = await sc.onArchivedDelete!(a.id);
                          if (!mounted) return;
                          if (err != null) {
                            // The row stays: the session is still there.
                            ReevToaster.show(
                              context,
                              message: err,
                              kind: ReevToastKind.warning,
                            );
                            return;
                          }
                          setState(() => sc.archived = [
                                for (final x in sc.archived)
                                  if (x.id != a.id) x,
                              ]);
                        },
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
