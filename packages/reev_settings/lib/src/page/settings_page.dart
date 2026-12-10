import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../nav/settings_section.dart';
import '../sections/appearance_section.dart';
import '../sections/common.dart';
import '../sections/general_section.dart';
import '../sections/migration_section.dart';
import '../sections/personalization_section.dart';
import '../sections/projects_section.dart';
import '../sections/other_sections.dart';
import '../sections/resource_sections.dart';
import '../state/settings_state.dart';
import '../widgets/parts.dart';

/// Breakpoints from the original grid: `md:grid-cols-[68px_1fr] lg:grid-cols-[268px_1fr]`.
const double settingsMdBreakpoint = 768;
const double settingsLgBreakpoint = 1024;

class SettingsBreadcrumbItem {
  const SettingsBreadcrumbItem(this.label, {this.onSelect});
  final String label;
  final VoidCallback? onSelect;
}

/// Port of `SettingsPage.tsx`: nav (sidebar / icon rail / chip strip),
/// breadcrumb header, titled content column, one section at a time.
class SettingsPage extends StatefulWidget {
  const SettingsPage({
    super.key,
    required this.controller,
    this.env = const SettingsEnv(),
    this.initialSection = SettingsSectionId.general,
    this.onBack,
    this.onOnboarding,
    this.onSectionChanged,
    this.sidebarFooter,
    this.breadcrumb = const [],
    this.phoneStartsAtHub = true,
    this.onHubChanged,
  });

  /// Phone layout: called (after the frame) whenever the hub list is shown or
  /// left, so a host can decide whether Back should leave the page.
  final ValueChanged<bool>? onHubChanged;

  /// On phone widths the page opens on a hub listing every section;
  /// a section drills in with a header back button (system back also works).
  final bool phoneStartsAtHub;
  final SettingsController controller;
  final SettingsEnv env;
  final SettingsSectionId initialSection;

  /// Back to workspace. Button shows only when set (like `onBack` in the source).
  final VoidCallback? onBack;

  /// Reopen the first-run flow. The reference mounts `OccupationOnboarding` as
  /// an app-level gate (Root.tsx) and lets settings reopen it by hand; that
  /// mount has not been ported here, so with no handler the entry is not
  /// rendered at all rather than rendered and inert.
  final VoidCallback? onOnboarding;

  /// Persist the last section (`writeLastSettingsSectionPreference`).
  final ValueChanged<SettingsSectionId>? onSectionChanged;

  /// `WorkspaceSidebarFooter` slot (account, theme, locale, logout). lg+ only.
  final Widget? sidebarFooter;

  /// Sub-page crumbs reported by a section (after the section label).
  final List<SettingsBreadcrumbItem> breadcrumb;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  /// The section the page was asked for, kept as asked. A hidden section never
  /// reaches the visible list (createSettingsPageConfig filters it), so build
  /// resolves this to the fallback and draws that while this stays the requested
  /// id. The divergence is deliberate: only build, through the resolver, and the
  /// next tap read it, and the persisted last-section preference is written from
  /// a tap, never from here. Storing the resolved id instead would defeat the
  /// fallback, so do not "fix" it.
  late SettingsSectionId _active = widget.initialSection;
  bool _hubValue = false;
  bool _hubInit = false;
  bool get _hub => _hubValue;
  set _hub(bool v) {
    if (_hubInit && v == _hubValue) return;
    _hubInit = true;
    _hubValue = v;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.onHubChanged?.call(_hubValue);
    });
  }

  @override
  void initState() {
    super.initState();
    _hub = widget.phoneStartsAtHub;
  }

  void _select(SettingsSectionId id) {
    setState(() {
      _active = id;
      _hub = false;
    });
    widget.onSectionChanged?.call(id);
  }

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final cfg = createSettingsPageConfig(isDesktop: widget.env.isDesktop);
    final visible = [
      for (final g in cfg.groups)
        for (final s in g.sections)
          if (isSettingsSectionAvailable(s.id, widget.env.isDesktop)) s,
    ];
    final active = resolveSettingsSectionForPlatform(
      resolveSettingsSection(_active),
      visible,
    );
    final def = visible.firstWhere((s) => s.id == active);
    final c = context.colors;
    final mq = MediaQuery.of(context);
    final k = mq.textScaler.scale(100) / 100;
    return MediaQuery(
      data: mq.copyWith(textScaler: TextScaler.linear(k)),
      child: ColoredBox(
        color: c.background,
        child: LayoutBuilder(
          builder: (context, box) {
            final w = box.maxWidth;
            final mode = w >= settingsLgBreakpoint
                ? _NavMode.sidebar
                : w >= settingsMdBreakpoint
                ? _NavMode.rail
                : _NavMode.strip;
            if (mode == _NavMode.strip) {
              return PopScope(
                canPop: _hub,
                onPopInvokedWithResult: (didPop, _) {
                  if (!didPop) setState(() => _hub = true);
                },
                child: _hub
                    ? _PhoneHub(
                        groups: cfg.groups,
                        env: widget.env,
                        active: active,
                        onSelect: _select,
                        onBack: widget.onBack,
                        onOnboarding: widget.onOnboarding,
                        footer: widget.sidebarFooter,
                      )
                    : Column(
                        children: [
                          _PhoneHeader(
                            title: def.title(l),
                            backLabel: l.settingsTitle,
                            onBack: () => setState(() => _hub = true),
                          ),
                          Expanded(
                            child: _SettingsContent(
                              def: def,
                              breadcrumb: widget.breadcrumb,
                              large: false,
                              showTitle: false,
                              child: ListenableBuilder(
                                listenable: widget.controller,
                                builder: (context, _) => _buildSection(
                                  active,
                                  SectionScope(
                                    controller: widget.controller,
                                    env: widget.env,
                                    l: l,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
              );
            }
            final nav = _SettingsNav(
              mode: mode,
              groups: cfg.groups,
              env: widget.env,
              active: active,
              onSelect: _select,
              onBack: widget.onBack,
              onOnboarding: widget.onOnboarding,
              footer: widget.sidebarFooter,
            );
            final content = _SettingsContent(
              def: def,
              breadcrumb: widget.breadcrumb,
              large: w >= settingsLgBreakpoint,
              child: ListenableBuilder(
                listenable: widget.controller,
                builder: (context, _) => _buildSection(
                  active,
                  SectionScope(
                    controller: widget.controller,
                    env: widget.env,
                    l: l,
                  ),
                ),
              ),
            );
            return Row(
              children: [
                SizedBox(
                  width: mode == _NavMode.sidebar ? 268 : 68,
                  child: nav,
                ),
                Expanded(child: content),
              ],
            );
          },
        ),
      ),
    );
  }

  Widget _buildSection(SettingsSectionId id, SectionScope s) => switch (id) {
    SettingsSectionId.personalization => PersonalizationSection(scope: s),
    SettingsSectionId.general => GeneralSection(scope: s),
    SettingsSectionId.appearance => AppearanceSection(scope: s),
    SettingsSectionId.modelProvider => ModelProviderSection(scope: s),
    SettingsSectionId.memory => MemorySection(scope: s),
    SettingsSectionId.subagents => SubagentsSection(scope: s),
    SettingsSectionId.plugin ||
    SettingsSectionId.plugins => PluginTabsSection(scope: s),
    SettingsSectionId.mcp => McpSection(scope: s),
    SettingsSectionId.skill => SkillsSection(scope: s),
    SettingsSectionId.commands => CommandsSection(scope: s),
    SettingsSectionId.hooks => HooksSection(scope: s),
    SettingsSectionId.browser => BrowserSection(scope: s),
    SettingsSectionId.remoteDevices => RemoteDevicesSection(scope: s),
    SettingsSectionId.computerUse => ComputerUseSection(scope: s),
    SettingsSectionId.shortcuts => ShortcutsSection(scope: s),
    SettingsSectionId.usage => UsageSection(scope: s),
    SettingsSectionId.projects => ProjectsSection(scope: s),
    SettingsSectionId.archives => ArchivesSection(scope: s),
    SettingsSectionId.migration => MigrationSection(scope: s),
    _ => const SizedBox.shrink(),
  };
}

enum _NavMode { sidebar, rail, strip }

class _SettingsNav extends StatelessWidget {
  const _SettingsNav({
    required this.mode,
    required this.groups,
    required this.env,
    required this.active,
    required this.onSelect,
    this.onBack,
    this.onOnboarding,
    this.footer,
  });
  final _NavMode mode;
  final List<SettingsSectionGroup> groups;
  final SettingsEnv env;
  final SettingsSectionId active;
  final ValueChanged<SettingsSectionId> onSelect;
  final VoidCallback? onBack;
  final VoidCallback? onOnboarding;
  final Widget? footer;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final back = onBack == null
        ? null
        : _NavButton(
            icon: Icons.arrow_back,
            label: l.workspaceBackToWorkspace,
            compact: mode != _NavMode.sidebar,
            filled: true,
            onTap: onBack!,
          );
    // The reference's manual-open hook with the mount removed: build the entry
    // only when a host can act on it. The label and icon stay in the catalog
    // for the day `OccupationOnboarding` is mounted.
    final Widget? onboarding = onOnboarding == null
        ? null
        : _NavButton(
            icon: Icons.rocket_launch_outlined,
            label: l.settingsOnboarding,
            compact: mode == _NavMode.rail,
            dashed: true,
            onTap: onOnboarding!,
          );
    List<Widget> items(SettingsSectionGroup g) => [
      for (final s in g.sections)
        if (isSettingsSectionAvailable(s.id, env.isDesktop))
          _NavButton(
            icon: s.icon,
            label: s.title(l),
            compact: mode == _NavMode.rail,
            selected: s.id == active,
            onTap: () => onSelect(s.id),
            scrollIntoView: mode == _NavMode.strip,
          ),
    ];
    if (mode == _NavMode.strip) {
      return DecoratedBox(
        decoration: BoxDecoration(
          border: Border(bottom: BorderSide(color: c.border)),
        ),
        child: SizedBox(
          height: 56,
          child: Semantics(
            container: true,
            label: l.settingsNavLabel,
            child: ListView(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 4,
                vertical: 4,
              ),
              children: [?back, for (final g in groups) ...items(g), ?onboarding]
                  .map(
                    (w) => Padding(
                      padding: const EdgeInsetsDirectional.only(end: 4),
                      child: w,
                    ),
                  )
                  .toList(),
            ),
          ),
        ),
      );
    }
    final sidebar = mode == _NavMode.sidebar;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SizedBox(height: 48),
        if (back != null)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(8, 12, 8, 12),
            child: back,
          ),
        Expanded(
          child: Semantics(
            container: true,
            label: l.settingsNavLabel,
            child: ListView(
              padding: const EdgeInsetsDirectional.fromSTEB(8, 0, 8, 12),
              children: [
                for (var gi = 0; gi < groups.length; gi++) ...[
                  if (gi > 0)
                    sidebar
                        ? const SizedBox(height: 16)
                        : Padding(
                            padding: const EdgeInsets.symmetric(vertical: 12),
                            child: Divider(height: 1, color: c.border),
                          ),
                  if (sidebar)
                    Padding(
                      padding: const EdgeInsetsDirectional.fromSTEB(
                        10,
                        0,
                        10,
                        4,
                      ),
                      child: Semantics(
                        header: true,
                        child: Text(
                          groups[gi].title(l),
                          style: context.typography.sm.copyWith(
                            color: c.foregroundSubtle,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ),
                    ),
                  for (final w in items(groups[gi]))
                    Padding(
                      padding: const EdgeInsets.only(bottom: 4),
                      child: w,
                    ),
                ],
                if (onboarding != null) ...[
                  const SizedBox(height: 16),
                  onboarding,
                ],
              ],
            ),
          ),
        ),
        if (sidebar && footer != null) footer!,
      ],
    );
  }
}

class _NavButton extends StatelessWidget {
  const _NavButton({
    required this.icon,
    required this.label,
    required this.onTap,
    this.compact = false,
    this.selected = false,
    this.filled = false,
    this.dashed = false,
    this.scrollIntoView = false,
  });
  final bool scrollIntoView;
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final bool compact, selected, filled, dashed;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final bg = selected ? c.selected : (filled ? c.surface : null);
    final body = Container(
      constraints: BoxConstraints(
        minHeight: ReevSpacing.minTouchTarget,
        minWidth: compact ? ReevSpacing.minTouchTarget : 0,
      ),
      padding: EdgeInsetsDirectional.symmetric(horizontal: compact ? 0 : 10),
      alignment: compact ? Alignment.center : AlignmentDirectional.centerStart,
      decoration: BoxDecoration(
        color: bg,
        borderRadius: context.shape.xlRadius,
        border: dashed ? Border.all(color: c.border) : null,
      ),
      child: compact
          ? Icon(icon, size: 18, color: c.foreground)
          : Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(icon, size: 16, color: c.foreground),
                const SizedBox(width: 8),
                Flexible(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.typography.base.copyWith(
                      color: c.foreground,
                    ),
                  ),
                ),
              ],
            ),
    );
    final item = Semantics(
      button: true,
      selected: selected,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: Tooltip(
        message: compact ? label : '',
        child: InkWell(
          borderRadius: context.shape.xlRadius,
          onTap: onTap,
          child: body,
        ),
      ),
    );
    return scrollIntoView && selected ? _EnsureVisible(child: item) : item;
  }
}

class _SettingsContent extends StatelessWidget {
  const _SettingsContent({
    required this.def,
    required this.child,
    required this.breadcrumb,
    required this.large,
    this.showTitle = true,
  });
  final bool showTitle;
  final SettingsSectionDef def;
  final Widget child;
  final List<SettingsBreadcrumbItem> breadcrumb;
  final bool large;
  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final crumbs = [SettingsBreadcrumbItem(def.title(l)), ...breadcrumb];
    final pad = large ? 32.0 : 16.0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SizedBox(
          height: crumbs.length < 2 ? (showTitle ? 48 : 0) : 48,
          child: crumbs.length < 2
              ? null
              : Semantics(
                  container: true,
                  label: l.settingsBreadcrumbLabel,
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 10,
                    ),
                    child: Row(
                      children: [
                        for (var i = 0; i < crumbs.length; i++) ...[
                          if (i > 0)
                            Icon(
                              Icons.chevron_right,
                              size: 16,
                              color: c.foregroundSubtle,
                              textDirection: Directionality.of(context),
                            ),
                          Flexible(
                            child: GestureDetector(
                              onTap: crumbs[i].onSelect,
                              child: Text(
                                crumbs[i].label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: t.base.copyWith(
                                  color: i == crumbs.length - 1
                                      ? c.foreground
                                      : c.foregroundSubtle,
                                ),
                              ),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
        ),
        Expanded(
          child: SingleChildScrollView(
            padding: EdgeInsetsDirectional.fromSTEB(
              pad,
              0,
              pad,
              large ? 40 : 32,
            ),
            child: Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  maxWidth: settingsContentMaxWidth,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (showTitle)
                      Wrap(
                        spacing: 12,
                        runSpacing: 8,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          Semantics(
                            header: true,
                            child: Text(
                              def.title(l),
                              style:
                                  (large ? t.settingsTitleLg : t.settingsTitle)
                                      .copyWith(
                                        color: c.foreground,
                                        fontWeight: FontWeight.w600,
                                      ),
                            ),
                          ),
                          if (crumbs.length < 2 && def.titleBadge != null)
                            SettingsTitleBadge(def.titleBadge!(l)),
                        ],
                      ),
                    SizedBox(height: showTitle ? 32 : 20),
                    child,
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

/// Scrolls its (selected) child into view once after first layout.
class _EnsureVisible extends StatefulWidget {
  const _EnsureVisible({required this.child});
  final Widget child;
  @override
  State<_EnsureVisible> createState() => _EnsureVisibleState();
}

class _EnsureVisibleState extends State<_EnsureVisible> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted)
        Scrollable.ensureVisible(
          context,
          alignment: 0.5,
          duration: Duration.zero,
        );
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

/// Phone header: separate floating glass cards (back button + title).
class _PhoneHeader extends StatelessWidget {
  const _PhoneHeader({required this.title, this.onBack, this.backLabel});
  final String title;
  final VoidCallback? onBack;
  final String? backLabel;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    // Icons.arrow_back mirrors itself in RTL.
    return SafeArea(
      bottom: false,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 12, 8),
        child: Row(
          children: [
            if (onBack != null) ...[
              Semantics(
                button: true,
                label: backLabel,
                excludeSemantics: true,
                child: ReevFakeGlass(
                  borderRadius: BorderRadius.circular(24),
                  child: InkWell(
                    borderRadius: BorderRadius.circular(24),
                    onTap: onBack,
                    child: SizedBox(
                      width: 48,
                      height: 48,
                      child: Icon(Icons.arrow_back, color: c.foreground),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 8),
            ],
            Expanded(
              child: ReevFakeGlass(
                borderRadius: BorderRadius.circular(24),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 18,
                      vertical: 6,
                    ),
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Semantics(
                        header: true,
                        child: Text(
                          title,
                          maxLines: 2, // wraps at large text instead of clipping
                          overflow: TextOverflow.ellipsis,
                          style: context.typography.lg.copyWith(
                            color: c.foreground,
                            fontWeight: FontWeight.w600,
                          ),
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
    );
  }
}

/// Phone hub: every section, grouped in cards, tap to drill in.
class _PhoneHub extends StatelessWidget {
  const _PhoneHub({
    required this.groups,
    required this.env,
    required this.active,
    required this.onSelect,
    this.onBack,
    this.onOnboarding,
    this.footer,
  });
  final List<SettingsSectionGroup> groups;
  final SettingsEnv env;
  final SettingsSectionId active;
  final ValueChanged<SettingsSectionId> onSelect;
  final VoidCallback? onBack, onOnboarding;
  final Widget? footer;
  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return Column(
      children: [
        _PhoneHeader(
          title: l.settingsTitle,
          onBack: onBack,
          backLabel: l.workspaceBackToWorkspace,
        ),
        Expanded(
          child: ListView(
            padding: const EdgeInsetsDirectional.fromSTEB(16, 16, 16, 24),
            children: [
              for (final g in groups) ...[
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                    start: 10,
                    bottom: 8,
                    top: 8,
                  ),
                  child: Text(
                    g.title(l),
                    style: t.sm.copyWith(
                      color: c.foregroundSubtle,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
                for (final s in g.sections.where(
                  (s) => isSettingsSectionAvailable(s.id, env.isDesktop),
                ))
                  Padding(
                    padding: const EdgeInsets.only(bottom: 4),
                    child: _NavButton(
                      icon: s.icon,
                      label: s.title(l),
                      selected: s.id == active,
                      onTap: () => onSelect(s.id),
                    ),
                  ),
                const SizedBox(height: 8),
              ],
              if (onOnboarding != null) ...[
                const SizedBox(height: 16),
                _NavButton(
                  icon: Icons.rocket_launch_outlined,
                  label: l.settingsOnboarding,
                  dashed: true,
                  onTap: onOnboarding!,
                ),
              ],
            ],
          ),
        ),
      ],
    );
  }
}
