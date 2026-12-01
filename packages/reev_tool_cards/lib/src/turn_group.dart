import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';

/// Port of lib/workDuration.ts: seconds rounded, min 1s, at most two non-zero
/// parts among d/h/m/s, no separator between number and unit ("1m 42s").
String formatWorkDuration(Duration d, {String lang = 'en'}) {
  var total = (d.inMilliseconds / 1000).round();
  if (total < 1) total = 1;
  final days = total ~/ 86400;
  final hours = (total % 86400) ~/ 3600;
  final mins = (total % 3600) ~/ 60;
  final secs = total % 60;
  final u = lang == 'ar'
      ? {'d': 'ي', 'h': 'س', 'm': 'د', 's': 'ث'}
      : {'d': 'd', 'h': 'h', 'm': 'm', 's': 's'};
  final parts = <String>[
    if (days > 0) '$days ${u['d']}',
    if (hours > 0) '$hours ${u['h']}',
    if (mins > 0) '$mins ${u['m']}',
    if (secs > 0 || (days + hours + mins) == 0) '$secs ${u['s']}',
  ];
  final out = parts.take(2).join(' ');
  return out;
}

enum TurnState { working, worked, workedNoDuration, stopped, interrupted }

/// How a response's tool steps are shown (user setting).
/// - liveBar (recommended default): while working, one live status bar shows
///   what is happening now; when the answer is done the bar disappears and a
///   "Worked for N s" line lets you expand the behind-the-scenes log. The log
///   can also be expanded during work.
/// - plain: no wrapper and no bar, plain tool rows as before.
/// - expandedLog: the log is always open (no bar).
enum ToolDisplayMode { liveBar, plain, expandedLog }

class TurnGroupHeader extends StatefulWidget {
  final TurnState state;
  final Duration? duration;
  final Widget child;
  /// Legacy: true forces the log open.
  final bool defaultOpen;
  final int toolCount;
  final ToolStrings l10n;
  /// Live one-line status shown in the bar while working.
  final String? barTitle;
  final ToolDisplayMode display;
  const TurnGroupHeader({
    super.key,
    required this.state,
    this.duration,
    required this.child,
    this.defaultOpen = false,
    this.toolCount = 0,
    this.l10n = const ToolStrings('en'),
    this.barTitle,
    this.display = ToolDisplayMode.liveBar,
  });
  @override
  State<TurnGroupHeader> createState() => _TurnGroupHeaderState();
}

class _TurnGroupHeaderState extends State<TurnGroupHeader> {
  bool? _manual; // sticks until the display mode or running state changes

  @override
  void didUpdateWidget(TurnGroupHeader old) {
    super.didUpdateWidget(old);
    if (old.display != widget.display ||
        (old.state == TurnState.working) != (widget.state == TurnState.working)) {
      _manual = null;
    }
  }

  bool get _open =>
      _manual ?? (widget.defaultOpen || widget.display == ToolDisplayMode.expandedLog);

  String _label() {
    final l = widget.l10n;
    final d = widget.duration == null
        ? ''
        : formatWorkDuration(widget.duration!, lang: l.locale);
    final base = switch (widget.state) {
      TurnState.working => d.isEmpty ? l.t('worked') : l.f('workingFor', d),
      TurnState.worked => d.isEmpty ? l.t('worked') : l.f('workedFor', d),
      TurnState.workedNoDuration => l.t('worked'),
      TurnState.stopped => l.t('stoppedWord'),
      TurnState.interrupted => l.t('interrupted'),
    };
    if (widget.state == TurnState.working || widget.toolCount <= 0) return base;
    return '$base \u00b7 ${l.f('toolsCount', widget.toolCount.toString())}';
  }

  @override
  Widget build(BuildContext context) {
    if (widget.display == ToolDisplayMode.plain) return widget.child;
    final running = widget.state == TurnState.working;
    final open = _open;
    void toggle() => setState(() => _manual = !open);
    final showBar = !open &&
        running &&
        widget.display == ToolDisplayMode.liveBar;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        ReevWorkingLine(
            label: _label(), expanded: open, onToggle: toggle, running: running),
        AnimatedSize(
          duration: const Duration(milliseconds: 200),
          alignment: AlignmentDirectional.topStart,
          curve: Curves.easeOutCubic,
          child: open
              ? Padding(
                  padding: const EdgeInsets.only(top: 4),
                  child: SizedBox(width: double.infinity, child: widget.child))
              : showBar
                  ? SizedBox(
                      width: double.infinity,
                      child: ReevWorkBar(
                          title: widget.barTitle ?? _label(),
                          running: true,
                          onTap: toggle))
                  : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }
}
