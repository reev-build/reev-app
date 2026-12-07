import 'dart:async';
import 'package:material_ui/material_ui.dart';
import '../l10n/strings.dart';

/// New tab launcher page (reference: screen recording of the old app,
/// t=162.25-166.5s, 382x850 px measured on a 360pt screen, 1px = 0.94pt,
/// +-1pt). Full-height page anchored to the trailing edge covering 87.7% of
/// the screen (315.7pt of 360), bg #000, the session dimmed in the 44.3pt
/// leading strip. Appears instantly (fully formed inside one 50ms step at
/// t=162.25-162.30, like the plan/ADD/model/mention sheets; the New task
/// drawer is the only sliding surface).
/// Top bar: chevron (tab list), tab pill (tab icon + "New tab" + close),
/// bare + (add tab), circled expand and circled close; page heading
/// "New tab" 18.8pt w700. Rows (75.4pt pitch): 38.6pt rounded-square icon
/// block (#161616, r9.4pt, icon 18.8pt #9A9A9A), name 14.1pt w600 #E8E8E8
/// ellipsized, description 11.3pt #777 ellipsized, "Open" pill right
/// (h25.4pt, #2A2A2A, r12.7pt, 12.2pt #E0E0E0). Short centered divider
/// (99pt x 1px #1A1A1A), then "App plugins" 14.1pt w700 with
/// "View all plugins >" 12.2pt #777, then plugin rows in the same shape.
/// The plugin list is a real loading state: [pluginsLoading] renders
/// shimmering skeleton rows (the recording pulses, never resolves on
/// screen); resolved renders [plugins] rows, or the canonical empty string
/// when the catalog is empty.
/// Content insets are the measured values (left 37.7pt, right 56.5pt from
/// the page edges, not symmetric in the recording); approximation +-5pt.
/// Tab/entry names come from the caller (catalog-driven); the recording's
/// names appear only in test fixtures.
class NewTabEntry {
  const NewTabEntry(
      {required this.id,
      required this.icon,
      required this.name,
      required this.description});
  final String id;
  final IconData icon;
  final String name;
  final String description;
}

class NewTabLauncher extends StatefulWidget {
  const NewTabLauncher({
    super.key,
    required this.builtinTabs,
    required this.plugins,
    this.pluginsLoading = false,
    this.onTabList,
    this.onCloseTab,
    this.onAddTab,
    this.onExpand,
    this.onClose,
    this.onOpenTab,
    this.onViewAllPlugins,
    this.onOpenPlugin,
    this.showTopBar = true,
    this.fillWidth = false,
  });

  final List<NewTabEntry> builtinTabs;
  final List<NewTabEntry> plugins;

  /// True while the app-plugin catalog loads: skeleton rows shimmer.
  final bool pluginsLoading;
  final VoidCallback? onTabList;
  final VoidCallback? onCloseTab;
  final VoidCallback? onAddTab;
  final VoidCallback? onExpand;
  final VoidCallback? onClose;
  final void Function(String id)? onOpenTab;
  final VoidCallback? onViewAllPlugins;
  final void Function(String id)? onOpenPlugin;

  /// Whether the page draws its own top bar: chevron (tab list), tab pill,
  /// add, expand, close. The recording's page carried that bar because there
  /// the launcher WAS the pane page, chrome included. Mounted under a pane
  /// that already draws a tab strip, it would be a second row of the same
  /// controls, so the caller passes false and the strip stays the only one.
  final bool showTopBar;

  /// Whether the page fills the surface it is given. The recording's page
  /// covered 87.7% of the screen with the session dimmed in the leading
  /// strip, which is [pageWidthFraction]; mounted as a pane body there is no
  /// session behind it, so the caller fills the pane instead.
  final bool fillWidth;

  static const double pageWidthFraction = 0.877;

  static const _pageBg = Color(0xFF000000);
  static const _block = Color(0xFF161616);
  static const _pill = Color(0xFF2A2A2A);
  static const _divider = Color(0xFF1A1A1A);
  static const _label = Color(0xFFE8E8E8);
  static const _icon = Color(0xFF9A9A9A);
  static const _faint = Color(0xFF777777);

  @override
  State<NewTabLauncher> createState() => _NewTabLauncherState();
}

class _NewTabLauncherState extends State<NewTabLauncher>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse = AnimationController(
      vsync: this, duration: const Duration(milliseconds: 1200));

  @override
  void initState() {
    super.initState();
    if (widget.pluginsLoading) _pulse.repeat(reverse: true);
  }

  @override
  void didUpdateWidget(NewTabLauncher old) {
    super.didUpdateWidget(old);
    if (widget.pluginsLoading && !_pulse.isAnimating) {
      _pulse.repeat(reverse: true);
    } else if (!widget.pluginsLoading && _pulse.isAnimating) {
      _pulse.stop();
    }
  }

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final w = widget.fillWidth
        ? double.infinity
        : MediaQuery.sizeOf(context).width * NewTabLauncher.pageWidthFraction;
    return Align(
      alignment: AlignmentDirectional.centerEnd,
      child: Container(
        key: const Key('new-tab-launcher'),
        width: w,
        height: double.infinity,
        color: NewTabLauncher._pageBg,
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (widget.showTopBar)
            Padding(
              padding: const EdgeInsets.fromLTRB(15.1, 9.4, 11.3, 0),
              child: SizedBox(
                height: 32,
                child: Row(children: [
                  InkWell(
                    key: const Key('tab-list-button'),
                    onTap: widget.onTabList,
                    borderRadius: BorderRadius.circular(7.5),
                    child: const Padding(
                      padding: EdgeInsets.all(3.8),
                      child: Icon(Icons.keyboard_arrow_down,
                          size: 15.1, color: NewTabLauncher._icon),
                    ),
                  ),
                  const SizedBox(width: 7.5),
                  Container(
                    key: const Key('new-tab-pill'),
                    height: 23.6,
                    decoration: BoxDecoration(
                      color: NewTabLauncher._block,
                      borderRadius: BorderRadius.circular(11.8),
                    ),
                    padding: const EdgeInsets.symmetric(horizontal: 9.4),
                    child: Row(mainAxisSize: MainAxisSize.min, children: [
                      const Icon(Icons.description_outlined,
                          size: 12.2, color: NewTabLauncher._icon),
                      const SizedBox(width: 5.7),
                      Text(s.t('newTab'),
                          style: const TextStyle(
                              fontSize: 13.2,
                              fontWeight: FontWeight.w600,
                              color: NewTabLauncher._label)),
                      const SizedBox(width: 9.4),
                      InkWell(
                        key: const Key('new-tab-pill-close'),
                        onTap: widget.onCloseTab,
                        borderRadius: BorderRadius.circular(5.7),
                        child: const Icon(Icons.close,
                            size: 10.4, color: NewTabLauncher._icon),
                      ),
                    ]),
                  ),
                  const Spacer(),
                  InkWell(
                    key: const Key('add-tab-button'),
                    onTap: widget.onAddTab,
                    borderRadius: BorderRadius.circular(7.5),
                    child: const Padding(
                      padding: EdgeInsets.all(3.8),
                      child: Icon(Icons.add,
                          size: 17, color: NewTabLauncher._icon),
                    ),
                  ),
                  const SizedBox(width: 15.1),
                  _CircleBtn(
                      key: const Key('expand-button'),
                      icon: Icons.open_in_full,
                      onTap: widget.onExpand),
                  const SizedBox(width: 7.5),
                  _CircleBtn(
                      key: const Key('page-close-button'),
                      icon: Icons.close,
                      onTap: widget.onClose),
                ]),
              ),
            ),
          Expanded(
            child: ListView(
              padding:
                  const EdgeInsetsDirectional.fromSTEB(37.7, 18.9, 56.5, 18.9),
              children: [
                Text(s.t('newTab'),
                    style: const TextStyle(
                        fontSize: 18.8,
                        fontWeight: FontWeight.w700,
                        color: NewTabLauncher._label)),
                const SizedBox(height: 18.9),
                for (final e in widget.builtinTabs)
                  _EntryRow(
                    key: Key('launcher-tab-${e.id}'),
                    entry: e,
                    onOpen: () => widget.onOpenTab?.call(e.id),
                  ),
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 15.1),
                  child: Center(
                    child: SizedBox(
                      width: 99,
                      child: Divider(
                          height: 1,
                          thickness: 1,
                          color: NewTabLauncher._divider),
                    ),
                  ),
                ),
                Row(children: [
                  Text(s.t('appPlugins'),
                      style: const TextStyle(
                          fontSize: 14.1,
                          fontWeight: FontWeight.w700,
                          color: NewTabLauncher._label)),
                  const SizedBox(width: 18.9),
                  InkWell(
                    key: const Key('view-all-plugins'),
                    onTap: widget.onViewAllPlugins,
                    borderRadius: BorderRadius.circular(7.5),
                    child: Row(children: [
                      Text(s.t('viewAllPlugins'),
                          style: const TextStyle(
                              fontSize: 12.2, color: NewTabLauncher._faint)),
                      const Icon(Icons.chevron_right,
                          size: 13.2, color: NewTabLauncher._faint),
                    ]),
                  ),
                ]),
                const SizedBox(height: 11.3),
                if (widget.pluginsLoading)
                  for (var i = 0; i < 4; i++)
                    _SkeletonRow(key: Key('plugin-skeleton-$i'), pulse: _pulse)
                else if (widget.plugins.isEmpty)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 11.3),
                    child: Text(s.t('noAppPlugins'),
                        style: const TextStyle(
                            fontSize: 12.2, color: NewTabLauncher._faint)),
                  )
                else
                  for (final e in widget.plugins)
                    _EntryRow(
                      key: Key('launcher-plugin-${e.id}'),
                      entry: e,
                      onOpen: () => widget.onOpenPlugin?.call(e.id),
                    ),
              ],
            ),
          ),
        ]),
      ),
    );
  }
}

class _CircleBtn extends StatelessWidget {
  const _CircleBtn({super.key, required this.icon, this.onTap});
  final IconData icon;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(16),
      child: Container(
        width: 32,
        height: 32,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(color: const Color(0xFF2E2E2E)),
        ),
        child: Icon(icon, size: 14.1, color: NewTabLauncher._icon),
      ),
    );
  }
}

class _EntryRow extends StatelessWidget {
  const _EntryRow({super.key, required this.entry, this.onOpen});
  final NewTabEntry entry;
  final VoidCallback? onOpen;
  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 75.4,
      child: Row(children: [
        Container(
          width: 38.6,
          height: 38.6,
          decoration: BoxDecoration(
            color: NewTabLauncher._block,
            borderRadius: BorderRadius.circular(9.4),
          ),
          child: Icon(entry.icon, size: 18.8, color: NewTabLauncher._icon),
        ),
        const SizedBox(width: 19.8),
        Expanded(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(entry.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                      fontSize: 14.1,
                      fontWeight: FontWeight.w600,
                      color: NewTabLauncher._label)),
              const SizedBox(height: 1.9),
              Text(entry.description,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                      fontSize: 11.3, color: NewTabLauncher._faint)),
            ],
          ),
        ),
        const SizedBox(width: 9.4),
        InkWell(
          key: Key('open-${entry.id}'),
          onTap: onOpen,
          borderRadius: BorderRadius.circular(12.7),
          child: Container(
            height: 25.4,
            padding: const EdgeInsets.symmetric(horizontal: 13.2),
            decoration: BoxDecoration(
              color: NewTabLauncher._pill,
              borderRadius: BorderRadius.circular(12.7),
            ),
            alignment: Alignment.center,
            child: Text(PaneStrings.of(context).t('openAction'),
                style: const TextStyle(
                    fontSize: 12.2, color: NewTabLauncher._label)),
          ),
        ),
      ]),
    );
  }
}

class _SkeletonRow extends StatelessWidget {
  const _SkeletonRow({super.key, required this.pulse});
  final Animation<double> pulse;
  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: pulse,
      builder: (context, child) => Opacity(
        // INFERRED pulse amplitude: the recording's zone brightness swings
        // roughly +-20 percent around its mean between samples.
        opacity: 0.8 + 0.2 * pulse.value,
        child: child,
      ),
      child: SizedBox(
        height: 70.7,
        child: Row(children: [
          Container(
            width: 38.6,
            height: 38.6,
            decoration: BoxDecoration(
              color: const Color(0xFF141414),
              borderRadius: BorderRadius.circular(9.4),
            ),
          ),
          const SizedBox(width: 19.8),
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                _bar(103.6),
                const SizedBox(height: 7.5),
                _bar(169.6),
              ],
            ),
          ),
          const SizedBox(width: 9.4),
          Container(
            width: 39.6,
            height: 20.7,
            decoration: BoxDecoration(
              color: NewTabLauncher._block,
              borderRadius: BorderRadius.circular(10.4),
            ),
          ),
        ]),
      ),
    );
  }

  static Widget _bar(double w) => Container(
        width: w,
        height: 8.5,
        decoration: BoxDecoration(
          color: NewTabLauncher._divider,
          borderRadius: BorderRadius.circular(3.8),
        ),
      );
}
