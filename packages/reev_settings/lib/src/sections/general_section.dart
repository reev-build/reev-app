import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'ask_auto_resolution_section.dart';
import 'common.dart';
import 'db_pool_idle_section.dart';
import 'db_profile_section.dart';
import 'execution_section.dart';
import 'power_section.dart';
import 'permission_timeout_section.dart';

/// Port of `GeneralSectionContent` (settingsPageHelpers.tsx). Row order and
/// grouping follow the source: language, interface mode, terminal, tool search,
/// proxy, updates, notifications, interaction, message stream, grouping, data.
class GeneralSection extends StatelessWidget {
  const GeneralSection({super.key, required this.scope});
  final SectionScope scope;

  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final c = scope.c;
    final env = scope.env;
    String localeLabel(SettingsLocalePref p) => switch (p) {
      SettingsLocalePref.system => l.settingsLocaleSystem,
      SettingsLocalePref.en => l.settingsLocaleEnUS,
      SettingsLocalePref.ar => 'العربية',
    };
    return SectionStack(
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsLocale,
              description: l.settingsLocaleDescription,
              control: SettingsSelect<SettingsLocalePref>(
                semanticLabel: l.settingsLocale,
                value: c.locale,
                options: [
                  for (final p in SettingsLocalePref.values)
                    (value: p, label: localeLabel(p)),
                ],
                onChanged: (v) => c.update((s) => s.locale = v),
              ),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              wide: true,
              label: l.settingsInterfaceMode,
              description: l.settingsInterfaceModeDescription,
              control: SettingsSelect<InterfaceMode>(
                semanticLabel: l.settingsInterfaceMode,
                value: c.interfaceMode,
                options: [
                  (
                    value: InterfaceMode.coding,
                    label: l.settingsInterfaceModeCoding,
                  ),
                  (
                    value: InterfaceMode.office,
                    label: l.settingsInterfaceModeOffice,
                  ),
                ],
                onChanged: (v) => c.update((s) => s.interfaceMode = v),
              ),
            ),
            SettingsRow(
              label: l.chatOfficeSuggestionsSetting,
              description: l.chatOfficeSuggestionsSettingDescription,
              control: SettingsSwitch(
                label: l.chatOfficeSuggestionsSetting,
                value: c.officeSuggestions,
                onChanged: c.interfaceMode == InterfaceMode.office
                    ? (v) => c.update((s) => s.officeSuggestions = v)
                    : null,
              ),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsTerminalProfile,
              description: l.settingsTerminalProfileDescription,
              control: switchControl(
                l.settingsTerminalProfile,
                c.terminalInheritProfile,
                (v) => c.update((s) => s.terminalInheritProfile = v),
              ),
            ),
            SettingsTextEntryRow(
              label: l.settingsTerminalFontFamily,
              description: l.settingsTerminalFontFamilyDescription,
              value: c.terminalFontFamily,
              hint: l.settingsTerminalFontFamilyPlaceholder,
              onSave: (v) => c.update((s) => s.terminalFontFamily = v),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            if (env.isWindows)
              SettingsRow(
                wide: true,
                label: l.settingsIntegratedTerminalShell,
                description: l.settingsIntegratedTerminalShellDescription,
                control: SettingsSelect<String>(
                  value: 'auto',
                  options: [
                    (
                      value: 'auto',
                      label: l.settingsIntegratedTerminalShellAuto,
                    ),
                  ],
                  onChanged: (_) {},
                ),
              ),
            SettingsRow(
              wide: true,
              label: l.settingsToolSearch,
              description: l.settingsToolSearchDescription,
              detail: null,
              control: SettingsSelect<ToolSearchMode>(
                semanticLabel: l.settingsToolSearch,
                value: c.toolSearchMode,
                options: [
                  (value: ToolSearchMode.auto, label: l.settingsToolSearchAuto),
                  (
                    value: ToolSearchMode.local,
                    label: l.settingsToolSearchLocal,
                  ),
                  (value: ToolSearchMode.off, label: l.settingsToolSearchOff),
                ],
                onChanged: (v) => c.update((s) => s.toolSearchMode = v),
              ),
            ),
            SettingsRow(
              label: l.settingsNativeSearchEnhancements,
              description: l.settingsNativeSearchEnhancementsDescription,
              control: switchControl(
                l.settingsNativeSearchEnhancements,
                c.nativeSearchEnhancements,
                (v) => c.update((s) => s.nativeSearchEnhancements = v),
              ),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsTextEntryRow(
              label: l.settingsHttpProxy,
              description: l.settingsHttpProxyDescription,
              value: c.httpProxy,
              hint: l.settingsHttpProxyPlaceholder,
              onSave: (v) => c.update((s) => s.httpProxy = v),
            ),
            SettingsTextEntryRow(
              label: l.settingsHttpProxyNoProxy,
              description: l.settingsHttpProxyNoProxyDescription,
              value: c.httpProxyNoProxy,
              hint: l.settingsHttpProxyNoProxyPlaceholder,
              onSave: (v) => c.update((s) => s.httpProxyNoProxy = v),
            ),
            SettingsTextEntryRow(
              label: l.settingsHttpProxyCaCertPath,
              description: l.settingsHttpProxyCaCertPathDescription,
              value: c.httpProxyCaCertPath,
              hint: l.settingsHttpProxyCaCertPathPlaceholder,
              onSave: (v) => c.update((s) => s.httpProxyCaCertPath = v),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsReceivePreviewUpdates,
              description: l.settingsReceivePreviewUpdatesDescription,
              control: switchControl(
                l.settingsReceivePreviewUpdates,
                c.receivePreviewUpdates,
                (v) => c.update((s) => s.receivePreviewUpdates = v),
              ),
            ),
            SettingsRow(
              label: l.settingsAutoDownloadAndInstallUpdates,
              description: l.settingsAutoDownloadAndInstallUpdatesDescription,
              control: switchControl(
                l.settingsAutoDownloadAndInstallUpdates,
                c.autoInstallUpdates,
                (v) => c.update((s) => s.autoInstallUpdates = v),
              ),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsNotification,
              description: l.settingsNotificationDescription,
              control: switchControl(
                l.settingsNotification,
                c.notificationEnabled,
                (v) => c.update((s) => s.notificationEnabled = v),
              ),
            ),
            SettingsRow(
              label: l.settingsNotificationSound,
              description: l.settingsNotificationSoundDescription,
              control: switchControl(
                l.settingsNotificationSound,
                c.notificationSound,
                (v) => c.update((s) => s.notificationSound = v),
              ),
            ),
            if (env.isDesktop && (env.isWindows || env.isLinux))
              SettingsRow(
                label: l.settingsCloseToTrayOnWindows,
                description: l.settingsCloseToTrayOnWindowsDescription,
                control: switchControl(
                  l.settingsCloseToTrayOnWindows,
                  c.closeToTray,
                  (v) => c.update((s) => s.closeToTray = v),
                ),
              ),
            SettingsRow(
              label: l.settingsKeepAwakeWhileRunning,
              description: l.settingsKeepAwakeWhileRunningDescription,
              control: switchControl(
                l.settingsKeepAwakeWhileRunning,
                c.keepAwake,
                (v) => c.update((s) => s.keepAwake = v),
              ),
            ),
          ],
        ),
        // Reference renders ReevPowerSettingsSection inside General, and hides
        // it entirely when the native side cannot take the setting (its mount
        // probe 404s off mobile). Ours gates on the same condition: mobile only.
        if (!env.isDesktop) PowerSection(scope: scope),
        SettingsGroupCard(
          children: [
            SettingsRow(
              wide: true,
              label: l.settingsZcodeInteractionBehavior,
              description: l.settingsZcodeInteractionBehaviorDescription,
              control: SettingsSelect<InteractionBehavior>(
                semanticLabel: l.settingsZcodeInteractionBehavior,
                value: c.interactionBehavior,
                options: [
                  (
                    value: InteractionBehavior.queue,
                    label: l.settingsZcodeInteractionBehaviorOptionQueue,
                  ),
                  (
                    value: InteractionBehavior.guide,
                    label: l.settingsZcodeInteractionBehaviorOptionGuide,
                  ),
                ],
                onChanged: (v) => c.update((s) => s.interactionBehavior = v),
              ),
            ),
            // The switch reads and writes the settings file the engine boots from, through the hub
            // route, and is gated on the wire like the permission-timeout row below: with no route
            // there is nothing to read and nothing to write, so there is no row.
            if (env.askAutoResolutionWire != null)
              AskAutoResolutionRow(scope: scope),
            // The "Keep complete model I/O" switch used to sit here. It was removed on purpose, not
            // lost: the reference (zcode.cjs, writeModelIODebugRecord) does have a
            // modelIoFullRetentionEnabled flag, but it governs a debug model-io dump and it never
            // removes the bound - off is compacted and capped at 64 MiB per session, on is
            // uncompacted and capped at 2 GiB with a reset valve and a warning. The switch could only
            // ever have promised "no size limits", which the reference does not offer either. Capture
            // is bounded by design: see crates/reev-agent-core/src/trajectory.rs.
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.settingsMessageStreamShowReasoning,
              description: l.settingsMessageStreamShowReasoningDescription,
              control: switchControl(
                l.settingsMessageStreamShowReasoning,
                c.showReasoning,
                (v) => c.update((s) => s.showReasoning = v),
              ),
            ),
            SettingsRow(
              label: l.settingsMessageStreamShowTodos,
              description: l.settingsMessageStreamShowTodosDescription,
              control: switchControl(
                l.settingsMessageStreamShowTodos,
                c.showTodos,
                (v) => c.update((s) => s.showTodos = v),
              ),
            ),
            SettingsRow(
              label: l.settingsToolGroupingExplore,
              description: l.settingsToolGroupingExploreDescription,
              control: switchControl(
                l.settingsToolGroupingExplore,
                c.groupExplore,
                (v) => c.update((s) => s.groupExplore = v),
              ),
            ),
            SettingsRow(
              label: l.settingsToolGroupingTerminal,
              description: l.settingsToolGroupingTerminalDescription,
              control: switchControl(
                l.settingsToolGroupingTerminal,
                c.groupTerminal,
                (v) => c.update((s) => s.groupTerminal = v),
              ),
            ),
            SettingsRow(
              label: l.settingsToolGroupingChanges,
              description: l.settingsToolGroupingChangesDescription,
              control: switchControl(
                l.settingsToolGroupingChanges,
                c.groupChanges,
                (v) => c.update((s) => s.groupChanges = v),
              ),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            SettingsTextEntryRow(
              label: l.settingsDataBaseDir,
              description: l.settingsDataBaseDirDescription,
              value: c.dataBaseDir,
              hint: '~',
              onSave: (v) => c.update((s) => s.dataBaseDir = v),
            ),
            if (c.allFilesAccess != null)
              SettingsRow(
                wide: true,
                label: l.filesAccessTitle,
                description: l.filesAccessDescription,
                control: c.allFilesAccess!
                    ? Text(l.filesAccessGranted)
                    : ReevButton(
                        label: l.filesAccessGrant,
                        variant: ReevButtonVariant.secondary,
                        onPressed: () => c.onRequestAllFiles?.call(),
                      ),
              ),
            // The reference's manual-open hook for its first-run flow
            // (`OccupationOnboarding`, reopenable from General). That flow is
            // not mounted in this app, so the row is not rendered: a permanent
            // "Open onboarding" button with no handler behind it is a control
            // that exists only to refuse. The strings stay in the catalog for
            // the day the flow is mounted.
          ],
        ),
        // Execution environment, above the 2P database block. The order is
        // ours: the reference's General section (SettingsPage.tsx:1846 @82a618d4,
        // <GeneralSectionContent>) has no execution block at that sha. Like the
        // 2P block it is always mounted: it renders nothing until the hub
        // bundle arrives, so a slow or missing channel leaves an empty slot,
        // never a broken page.
        ExecutionSection(scope: scope),
        // How long an unanswered permission prompt waits before it denies
        // itself. Gated on the wire, like the power card above it: no route (a
        // fixture, a host without the settings endpoint) means no row, and no
        // empty gap where one would be.
        if (env.permissionTimeoutWire != null)
          PermissionTimeoutSection(scope: scope),
        // The 2P database block is always here, on every platform and in
        // every load state: no profile yet means an empty form to fill in,
        // and a failed fetch means the form plus the failure on it. It never
        // disappears because something underneath it failed.
        DbProfileSection(scope: scope),
        // The 2P pool's idle window, directly under the block it belongs to. Gated on the route like
        // the permission-timeout row above: no route means no row. It stays visible with no profile
        // configured because the value is what the worker reads at every idle check, and this row is
        // the only way to set it.
        if (env.dbPoolIdleWire != null) DbPoolIdleSection(scope: scope),
      ],
    );
  }
}
