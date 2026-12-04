import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';
import 'theme.dart';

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
  return parts.take(2).join(' ');
}

enum TurnState { working, worked, workedNoDuration, stopped, interrupted }

/// Port of AssistantHistoryStatus: "Worked for 1s >" row with bottom border at
/// 50% alpha, chevron (rotates 90deg when open), body below with pt-5.
class TurnGroupHeader extends StatefulWidget {
  final TurnState state;
  final Duration? duration;
  final Widget child;
  final bool defaultOpen;

  /// Controlled open state. When non-null the owner decides: the header
  /// renders [open] and reports taps through [onOpenChanged] instead of
  /// keeping its own copy. A rebuild then can never reset the group.
  final bool? open;
  final ValueChanged<bool>? onOpenChanged;

  /// When > 0 and the turn is finished, the label ends with "· N tools".
  final int toolCount;

  /// Append "· N tools" to the finished label (default true). The phone
  /// shell turns it off: the old app shows only "Worked for 17 s".
  final bool showToolCount;
  final ToolStrings l10n;
  const TurnGroupHeader({
    super.key,
    required this.state,
    this.duration,
    required this.child,
    this.defaultOpen = false,
    this.open,
    this.onOpenChanged,
    this.toolCount = 0,
    this.showToolCount = true,
    this.l10n = const ToolStrings('en'),
  });
  @override
  State<TurnGroupHeader> createState() => _TurnGroupHeaderState();
}

class _TurnGroupHeaderState extends State<TurnGroupHeader> {
  late bool _open = widget.open ?? widget.defaultOpen;

  @override
  void didUpdateWidget(TurnGroupHeader old) {
    super.didUpdateWidget(old);
    final o = widget.open;
    if (o != null && o != _open) _open = o;
  }

  void _toggle() {
    final next = !_open;
    setState(() => _open = next);
    widget.onOpenChanged?.call(next);
  }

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
    final finished = widget.state != TurnState.working;
    if (!finished || widget.toolCount <= 0 || !widget.showToolCount) return base;
    return '$base \u00b7 ${l.f('toolsCount', widget.toolCount.toString())}';
  }

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    Widget chev = Icon(Icons.chevron_right, size: 16, color: c.subtlest);
    if (rtl) chev = Transform.flip(flipX: true, child: chev);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(
        padding: const EdgeInsets.only(bottom: 4),
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: Semantics(
            button: true,
            expanded: _open,
            child: InkWell(
              key: const Key('worked-for'),
              onTap: _toggle,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  Flexible(
                      child: Text(_label(),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(color: c.subtle, fontSize: 13, height: 20 / 13))),
                  ...[
                    const SizedBox(width: 8),
                    Opacity(
                        opacity: 0.7,
                        child: AnimatedRotation(
                            turns: _open ? 0.25 : 0,
                            duration: context.motion
                                .effective(const Duration(milliseconds: 200)),
                            child: chev)),
                  ],
                ]),
              ),
            ),
          ),
        ),
      ),
      if (_open)
        Padding(padding: const EdgeInsets.only(top: 4), child: widget.child),
    ]);
  }
}
