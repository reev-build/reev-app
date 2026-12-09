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

/// Port of AssistantHistoryStatus: "Worked for 1s >" row with a bottom border
/// at 50% alpha, a chevron that turns 90 degrees when open, and the body below.
///
/// Two deliberate departures, so neither reads as parity:
/// - The chevron is always drawn and the row always toggles. The reference
///   draws the chevron only when the group does not open by default, because in
///   that case it forces the collapsible open (`open = defaultOpen ? true :
///   historyOpen`, with `onOpenChange` undefined) and drops the toggle with it.
///   A reader who can close a group that opened by default is better than one
///   who cannot, so we keep the toggle and the chevron that advertises it. The
///   pane carries that interaction: _userTouched in row_view.dart makes the
///   reader's choice win over the automatic collapse at the end of the turn.
/// - The tap target is 44px minimum height, where the reference is an inline
///   button the size of its text. An accessibility choice, not an omission.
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
    required this.l10n,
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
    // Icon mirrors chevron_right on its own in a right-to-left layout, so the
    // icon stays chevron_right and only the turn below follows the direction.
    final chev = Icon(Icons.chevron_right, size: 16, color: c.subtlest);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(
        padding: const EdgeInsets.only(bottom: 4),
        // AssistantHistoryStatus draws border-b on --color-border/50 under the
        // status row. It was described here and not drawn until now.
        decoration: BoxDecoration(
          border: Border(
            bottom: BorderSide(color: c.border.withValues(alpha: 0.5)),
          ),
        ),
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
                            turns: _open ? (rtl ? -0.25 : 0.25) : 0,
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
      // Known difference from the reference, deliberate: the reference fades the
      // child out on collapse (zcode-collapsible-fade-out) as well as animating
      // the height. Here the body unmounts when the group closes, so there is
      // nothing left to fade. Keeping it mounted to fade would trade real memory
      // for a 300ms effect on sessions with hundreds of collapsed groups, so the
      // fade-out is intentionally absent; if it is ever wanted, do it with an
      // overlay, not by keeping the body mounted.
      //
      // Reference: Radix collapsible animates the content height, 300ms
      // ease-in-out, with a child fade (styles.css zcode-collapsible-up /
      // zcode-collapsible-fade-out), and prefers-reduced-motion drops the
      // animation entirely. context.motion.effective is this port's
      // reduced-motion branch, so a reduced-motion user gets the instant swap.
      Builder(builder: (context) {
        final d = context.motion.effective(const Duration(milliseconds: 300));
        final body = _open
            ? Padding(
                padding: const EdgeInsets.only(top: 4),
                child: TweenAnimationBuilder<double>(
                  tween: Tween<double>(begin: 0, end: 1),
                  duration: context.motion
                      .effective(const Duration(milliseconds: 300)),
                  curve: Curves.easeInOut,
                  builder: (context, v, child) =>
                      Opacity(opacity: v, child: child),
                  child: widget.child,
                ),
              )
            : const SizedBox(width: double.infinity);
        // Reduced motion: swap in one frame, exactly like the reference's
        // `animation: none` branch. A zero-duration AnimatedSize is not just
        // redundant here, it re-dirties itself during its own layout and throws.
        if (d == Duration.zero) return body;
        return AnimatedSize(
          duration: d,
          curve: Curves.easeInOut,
          alignment: Alignment.topCenter,
          child: body,
        );
      }),
    ]);
  }
}
