import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Port of `lib/settingsNavigation.ts` SettingsSectionId.
enum SettingsSectionId {
  general,
  appearance,
  personalization,
  migration,
  browser,
  modelProvider,
  remoteDevices,
  memory,
  plugin,
  mcp,
  skill,
  plugins,
  archives,
  usage,
  projects,
  subagents,
  commands,
  hooks,
  workspaceFileSearch,
  computerUse,
  automations,
  shortcuts;

  /// Original string id (used for persistence and deep links).
  String get wireName => name;

  static SettingsSectionId? parse(String? value) {
    for (final s in values) {
      if (s.name == value) return s;
    }
    return null;
  }
}

/// Sections hidden by product decision in the original
/// (`HIDDEN_SETTINGS_SECTIONS`): automations is a workspace main view,
/// plugins is the legacy marketplace id, workspaceFileSearch is parked.
const hiddenSettingsSections = <SettingsSectionId>{
  SettingsSectionId.automations,
  SettingsSectionId.plugins,
  SettingsSectionId.workspaceFileSearch,
};

bool isSettingsSectionEnabled(SettingsSectionId s) =>
    !hiddenSettingsSections.contains(s);

/// `resolveSettingsSection`: legacy `plugins` maps to `plugin`.
SettingsSectionId resolveSettingsSection(
  SettingsSectionId section, [
  SettingsSectionId fallback = SettingsSectionId.general,
]) {
  if (section == SettingsSectionId.plugins) return SettingsSectionId.plugin;
  return isSettingsSectionEnabled(section) ? section : fallback;
}

/// `isSettingsSectionAvailable`: remote devices are desktop only.
bool isSettingsSectionAvailable(SettingsSectionId s, bool isDesktop) =>
    isDesktop || s != SettingsSectionId.remoteDevices;

enum SettingsSectionGroupId { basics, agentCapabilities, dataAndStats }

class SettingsSectionDef {
  const SettingsSectionDef({
    required this.id,
    required this.icon,
    required this.title,
    required this.group,
    this.titleBadge,
  });
  final SettingsSectionId id;
  final IconData icon;
  final String Function(ReevL10n l) title;
  final String Function(ReevL10n l)? titleBadge;
  final SettingsSectionGroupId group;
}

class SettingsSectionGroup {
  const SettingsSectionGroup(this.id, this.title, this.sections);
  final SettingsSectionGroupId id;
  final String Function(ReevL10n l) title;
  final List<SettingsSectionDef> sections;
}

// Same order as BASE_SETTINGS_SECTIONS in settingsPageConfig.ts.
final List<SettingsSectionDef> _base = [
  SettingsSectionDef(
    id: SettingsSectionId.general,
    icon: Icons.tune,
    title: (l) => l.settingsSystemTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.appearance,
    icon: Icons.palette_outlined,
    title: (l) => l.settingsAppearanceTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.modelProvider,
    icon: Icons.inventory_2_outlined,
    title: (l) => l.settingsModelProviderTitle,
    group: SettingsSectionGroupId.basics,
  ),
  // The reference puts Personalization first in the Agent capabilities group, ahead of Memory, and this
  // follows it: the editor for the file every session reads belongs at the top of the group that holds
  // what the agent knows.
  SettingsSectionDef(
    id: SettingsSectionId.personalization,
    icon: Icons.person_outline,
    title: (l) => l.settingsPersonalizationTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.memory,
    icon: Icons.psychology_outlined,
    title: (l) => l.settingsMemory,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.subagents,
    icon: Icons.smart_toy_outlined,
    title: (l) => l.settingsSubagentsTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.plugin,
    icon: Icons.extension_outlined,
    title: (l) => l.settingsPluginsTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.mcp,
    icon: Icons.cable_outlined,
    title: (l) => l.settingsMcpTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.skill,
    icon: Icons.auto_fix_high_outlined,
    title: (l) => l.settingsSkillsTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.commands,
    icon: Icons.terminal,
    title: (l) => l.settingsCommandsTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.automations,
    icon: Icons.alarm,
    title: (l) => l.settingsAutomationsTitle,
    titleBadge: (l) => l.settingsAutomationsBetaBadge,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.hooks,
    icon: Icons.anchor,
    title: (l) => l.settingsHooksTitle,
    group: SettingsSectionGroupId.agentCapabilities,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.browser,
    icon: Icons.public,
    title: (l) => l.settingsBrowserTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.remoteDevices,
    icon: Icons.storage_outlined,
    title: (l) => l.settingsRemoteDevicesTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.computerUse,
    icon: Icons.desktop_windows_outlined,
    title: (l) => l.settingsComputerUseTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.shortcuts,
    icon: Icons.keyboard_outlined,
    title: (l) => l.settingsShortcutsTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.workspaceFileSearch,
    icon: Icons.find_in_page_outlined,
    title: (l) => l.settingsWorkspaceFileSearchTitle,
    group: SettingsSectionGroupId.basics,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.usage,
    icon: Icons.bar_chart,
    title: (l) => l.settingsUsageTitle,
    group: SettingsSectionGroupId.dataAndStats,
  ),
  // The reference's project management section (`settingsPageConfig.ts:196-201`), between
  // Usage and Archives in dataAndStats. Its rows come from one readTree and its two changes
  // are a soft delete and a restore; see projects_section.dart for why the session count is
  // read at the click.
  SettingsSectionDef(
    id: SettingsSectionId.projects,
    icon: Icons.folder_outlined,
    title: (l) => l.settingsProjectsNav,
    group: SettingsSectionGroupId.dataAndStats,
  ),
  SettingsSectionDef(
    id: SettingsSectionId.archives,
    icon: Icons.archive_outlined,
    title: (l) => l.archivesNav,
    group: SettingsSectionGroupId.dataAndStats,
  ),
  // Row 9: the reference's Migration section, whose id this enum has carried since the
  // port and whose nav row, body and strings were missing. Not gated on the platform: the
  // reference hides it behind `isDesktop` because Claude Code runs on a desktop, and here
  // the host is the phone (with a Debian environment that can run it), so the section asks
  // its own host whether there is history to import instead of guessing from the screen.
  SettingsSectionDef(
    id: SettingsSectionId.migration,
    icon: Icons.history,
    title: (l) => l.settingsMigrationTitle,
    group: SettingsSectionGroupId.dataAndStats,
  ),
];

/// Port of `createSettingsPageConfig`.
({List<SettingsSectionGroup> groups, List<SettingsSectionDef> sections})
createSettingsPageConfig({bool isDesktop = false}) {
  final sections = _base.where((s) {
    if (s.id == SettingsSectionId.computerUse && !isDesktop) return false;
    return isSettingsSectionEnabled(s.id);
  }).toList();
  String Function(ReevL10n) t(SettingsSectionGroupId g) => switch (g) {
    SettingsSectionGroupId.basics => (l) => l.settingsSidebarGroupBasics,
    SettingsSectionGroupId.agentCapabilities =>
      (l) => l.settingsSidebarGroupAgentCapabilities,
    SettingsSectionGroupId.dataAndStats =>
      (l) => l.settingsSidebarGroupDataAndStats,
  };
  final groups = [
    for (final g in SettingsSectionGroupId.values)
      SettingsSectionGroup(g, t(g), [
        for (final s in sections)
          if (s.group == g) s,
      ]),
  ].where((g) => g.sections.isNotEmpty).toList();
  return (groups: groups, sections: sections);
}

/// Port of `resolveSettingsSectionForPlatform`.
SettingsSectionId resolveSettingsSectionForPlatform(
  SettingsSectionId section,
  List<SettingsSectionDef> visible, [
  SettingsSectionId fallback = SettingsSectionId.general,
]) {
  if (visible.any((s) => s.id == section)) return section;
  if (visible.any((s) => s.id == fallback)) return fallback;
  return visible.isEmpty ? SettingsSectionId.general : visible.first.id;
}
