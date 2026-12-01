import 'package:flutter/widgets.dart';

/// Plug-in points for feature tracks.
class ReevSlots {
  const ReevSlots({
    this.home,
    this.session,
    this.sidebar,
    this.sidePane,
    this.terminal,
    this.settings,
    this.diff,
    this.git,
  });

  /// Welcome hero + composer card + suggestion chips (original mobile home).
  final WidgetBuilder? home;
  final Widget Function(BuildContext, String sessionId)? session;

  /// Left sidebar content (New task, Automations, Plugin Marketplace, task
  /// list, projects, footer account + settings).
  final WidgetBuilder? sidebar;

  /// Right side pane (file tree / git / preview tabs).
  final WidgetBuilder? sidePane;
  final WidgetBuilder? terminal;
  final WidgetBuilder? settings;
  final Widget Function(BuildContext, String path)? diff;

  /// Git pane (usually mounted inside the side pane).
  final WidgetBuilder? git;
}

class ReevSlotsScope extends InheritedWidget {
  const ReevSlotsScope({super.key, required this.slots, required super.child});
  final ReevSlots slots;
  static ReevSlots of(BuildContext c) =>
      c.dependOnInheritedWidgetOfExactType<ReevSlotsScope>()?.slots ??
      const ReevSlots();
  @override
  bool updateShouldNotify(ReevSlotsScope o) => o.slots != slots;
}
