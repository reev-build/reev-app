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

/// Default keymap ported from @zcode/shared shortcutCommands.ts (supplied by
/// BE verbatim): command id -> default bindings. Shown as-is on Android;
/// CmdOrCtrl = meta on mac, ctrl elsewhere. User overrides replace the whole
/// group per command (no merge) once override editing is wired.
const Map<String, List<String>> _shortcutDefaultBindings = {
  'newTask': ['CmdOrCtrl+n'],
  'composerSend': ['Enter'],
  'composerInsertNewline': ['Shift+Enter'],
  'openWorkspace': ['CmdOrCtrl+o'],
  'closeActiveContext': ['CmdOrCtrl+w'],
  'toggleSidebar': ['CmdOrCtrl+b'],
  'switchTheme': ['CmdOrCtrl+Shift+l'],
  'toggleSidePane': ['CmdOrCtrl+Alt+b'],
  'toggleSidePaneFullView': ['CmdOrCtrl+Shift+f'],
  'toggleTerminal': ['CmdOrCtrl+j'],
  'previousConversation': ['CmdOrCtrl+Shift+['],
  'nextConversation': ['CmdOrCtrl+Shift+]'],
  'toggleInterfaceMode': ['CmdOrCtrl+Shift+u'],
  'openOnboarding': ['CmdOrCtrl+Shift+o'],
  'navigateBack': ['CmdOrCtrl+['],
  'navigateForward': ['CmdOrCtrl+]'],
  'openModelMenu': ['Ctrl+m'],
  'cycleSessionMode': ['Ctrl+Shift+m'],
  'cycleThoughtLevel': ['Ctrl+t'],
  'findInTask': ['CmdOrCtrl+f'],
  'openCommandCenter': ['CmdOrCtrl+k', 'CmdOrCtrl+Shift+p'],
  'openSettings': ['CmdOrCtrl+,'],
  'zoomIn': ['CmdOrCtrl+='],
  'zoomOut': ['CmdOrCtrl+-'],
  'resetZoom': ['CmdOrCtrl+0'],
};

/// Display form of one stored binding: `CmdOrCtrl` renders as `Cmd` on
/// Apple platforms and `Ctrl` everywhere else (the raw token must never
/// reach the table).
String shortcutBindingLabel(String binding) {
  const apple = {TargetPlatform.macOS, TargetPlatform.iOS};
  final mod = apple.contains(defaultTargetPlatform) ? 'Cmd' : 'Ctrl';
  return binding.replaceAll('CmdOrCtrl', mod);
}

/// Reference command list (SHORTCUT_COMMANDS from @zcode/shared, ported
/// labels + default keymap): the hub ships no keymap to the phone shell, so
/// the table shows the reference defaults until user overrides are wired.
List<ShortcutItem> _referenceShortcuts(ReevL10n l) {
  ShortcutItem item(String id, String command, {String scope = 'Global'}) {
    final defaults = _shortcutDefaultBindings[id] ?? const <String>[];
    return ShortcutItem(
      command: command,
      binding: defaults.isEmpty
          ? l.settingsShortcutsNotSet
          : defaults.map(shortcutBindingLabel).join(', '),
      scope: scope,
    );
  }

  return [
    item('newTask', l.settingsShortcutsCommandNewTask),
    item(
      'composerSend',
      l.settingsShortcutsCommandComposerSend,
      scope: 'Composer',
    ),
    item(
      'composerInsertNewline',
      l.settingsShortcutsCommandComposerInsertNewline,
      scope: 'Composer',
    ),
    item('openWorkspace', l.settingsShortcutsCommandOpenWorkspace),
    item('closeActiveContext', l.settingsShortcutsCommandCloseActiveContext),
    item('toggleSidebar', l.settingsShortcutsCommandToggleSidebar),
    item('switchTheme', l.settingsShortcutsCommandSwitchTheme),
    item('toggleSidePane', l.settingsShortcutsCommandToggleSidePane),
    item(
      'toggleSidePaneFullView',
      l.settingsShortcutsCommandToggleSidePaneFullView,
    ),
    item('toggleTerminal', l.settingsShortcutsCommandToggleTerminal),
    item(
      'previousConversation',
      l.settingsShortcutsCommandPreviousConversation,
    ),
    item('nextConversation', l.settingsShortcutsCommandNextConversation),
    item('toggleInterfaceMode', l.settingsShortcutsCommandToggleInterfaceMode),
    item('openOnboarding', l.settingsShortcutsCommandOpenOnboarding),
    item('navigateBack', l.settingsShortcutsCommandNavigateBack),
    item('navigateForward', l.settingsShortcutsCommandNavigateForward),
    item('openModelMenu', l.settingsShortcutsCommandOpenModelMenu),
    item('cycleSessionMode', l.settingsShortcutsCommandCycleSessionMode),
    item('cycleThoughtLevel', l.settingsShortcutsCommandCycleThoughtLevel),
    item('findInTask', l.settingsShortcutsCommandFindInTask),
    item('openCommandCenter', l.settingsShortcutsCommandOpenCommandCenter),
    item('openSettings', l.settingsShortcutsCommandOpenSettings),
    item('zoomIn', l.settingsShortcutsCommandZoomIn),
    item('zoomOut', l.settingsShortcutsCommandZoomOut),
    item('resetZoom', l.settingsShortcutsCommandResetZoom),
  ];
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
        final source = widget.scope.c.shortcuts.isNotEmpty
            ? widget.scope.c.shortcuts
            : _referenceShortcuts(widget.scope.l);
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

/// Port of `UsageStatsSection`: stat cards, trend bars, heatmap-lite.
/// The reference hides provider accounts / coding plans / quota for local
/// standalone apps, so the "plan" tab is not ported - this is the app-usage
/// view only.
class UsageSection extends StatelessWidget {
  const UsageSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final u = scope.c.usage;
    // Bars scale to the busiest day shown (real counts are millions).
    final peak = u == null ? 0 : u.daily.fold<int>(0, (m, v) => v > m ? v : m);
    final c = context.colors;
    final t = context.typography;
    String fmt(int n) => formatCount(n);
    Widget stat(String label, String value, {String? note, Key? valueKey}) => Expanded(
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
              key: valueKey,
              style: t.xl.copyWith(
                color: c.foreground,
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
      ),
    );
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
                // Cost is approximate when the store flagged it estimated or
                // could not price some calls; no cost field shows a dash.
                () {
                  final approx = u.costEstimated || u.unpricedCalls > 0;
                  final v = u.costUsd;
                  return stat(
                    approx ? l.settingsBudgetCostEstimatedLabel : l.settingsBudgetCostLabel,
                    v == null ? '-' : '${approx ? '~' : ''}${formatUsd(v)}',
                    valueKey: const ValueKey('usage-cost'),
                    note: u.unpricedCalls > 0 ? l.settingsBudgetCostUnpriced(u.unpricedCalls) : null,
                  );
                }(),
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
                        for (var i = 3; i < 6; i++) ...[
                          if (i > 3) const SizedBox(width: 12),
                          cards[i],
                        ],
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
                        for (var i = 0; i < u.daily.length; i++)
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
                                        ? (u.daily[i] / peak).clamp(0.03, 1.0)
                                        : 0.03,
                                    child: DecoratedBox(
                                      decoration: BoxDecoration(
                                        color: c.primary,
                                        borderRadius: BorderRadius.circular(3),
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
          ),
        ],
        if (scope.c.onBudgetSet != null || scope.c.budget != null)
          BudgetSection(scope: scope),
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
                    onPressed: sc.onUnarchiveAll == null
                        ? null
                        : () => sc.onUnarchiveAll!(),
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
                        onSelected: (v) {
                          if (v == 'unarchive') sc.onUnarchive?.call(a.id);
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
