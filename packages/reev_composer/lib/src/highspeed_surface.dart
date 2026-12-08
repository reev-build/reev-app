import 'dart:async';
import 'dart:ui' show FontFeature;

import 'package:material_ui/material_ui.dart';
import 'package:reev_state/reev_state.dart' hide Row;

/// Rows 28/29: the toolbar's highspeed card surface.
///
/// The reference draws three things while a card is live - the model indicator
/// (highspeed/HighspeedModelIndicator.tsx @82a618d4), the countdown
/// (V4ComposerToolbar.tsx:135-175) and, in place of a switchable picker, the
/// locked model (V4ComposerToolbar.tsx:1377-1391). All three are read off
/// [HighspeedCardController]; nothing here keeps a second copy of the card, a
/// second clock, or a reason to believe a turn is accelerated that the state
/// layer does not hold.

/// Remaining time as `HH:MM:SS`, the shape the reference prints
/// (highspeed/highspeedTime.ts:1-8): whole seconds rounded up, clamped at zero
/// so the toolbar shows 00:00:00 rather than a clock that runs backwards.
String formatHighspeedRemaining(Duration remaining) {
  final ms = remaining.inMilliseconds;
  final total = ms <= 0 ? 0 : (ms + 999) ~/ 1000;
  String two(int v) => v.toString().padLeft(2, '0');
  return '${two(total ~/ 3600)}:${two((total % 3600) ~/ 60)}:${two(total % 60)}';
}

/// `HH:MM` in local time: the absolute expiry the countdown's accessible label
/// carries, so the number on screen is not the only way to know when the card
/// dies.
String formatHighspeedClock(DateTime at) {
  final local = at.toLocal();
  String two(int v) => v.toString().padLeft(2, '0');
  return '${two(local.hour)}:${two(local.minute)}';
}

/// The model slot during an accelerated turn: the card's model plus the
/// catalog's "Highspeed" word, with the model the session would otherwise have
/// run on as the tooltip. The caller decides whether to draw it (phase
/// `active` only); this widget only says what a live card looks like.
class HighspeedModelIndicator extends StatelessWidget {
  const HighspeedModelIndicator({
    super.key,
    required this.model,
    required this.label,
    required this.originalModelLabel,
  });

  /// The card's model, as the host issued it.
  final String model;

  /// The catalog's "Highspeed" word (`chat.highspeed.label`).
  final String label;

  /// The session's own model, in the catalog's sentence for it
  /// (`chat.highspeed.originalModel`).
  final String originalModelLabel;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final text = model.trim().isEmpty ? label : '${model.trim()} $label';
    return Tooltip(
      message: originalModelLabel,
      child: Semantics(
        label: text,
        // The Text below already carries the words; a label on top would make
        // the node read the model twice.
        excludeSemantics: true,
        child: Padding(
          key: const ValueKey('composer.highspeed.indicator'),
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 8),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.flash_on, size: 16, color: theme.colorScheme.primary),
              const SizedBox(width: 4),
              Flexible(
                child: Text(
                  text,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: theme.colorScheme.primary,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// The live card's remaining time, re-read once a second from the controller's
/// own clock. Each tick also asks the controller to notice an expiry, so a card
/// that dies while the user sits idle leaves `active` from here rather than
/// waiting for the next send.
class HighspeedCountdown extends StatefulWidget {
  const HighspeedCountdown({
    super.key,
    required this.controller,
    required this.expiresAtLabel,
    required this.remainingLabel,
  });

  final HighspeedCardController controller;

  /// `chat.highspeed.expiresAt`, with the local `HH:MM`.
  final String Function(String time) expiresAtLabel;

  /// `chat.highspeed.remainingTime`, with the `HH:MM:SS` on screen.
  final String Function(String time) remainingLabel;

  @override
  State<HighspeedCountdown> createState() => _HighspeedCountdownState();
}

class _HighspeedCountdownState extends State<HighspeedCountdown> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (!mounted) return;
      setState(() {});
      unawaited(widget.controller.tick());
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final card = widget.controller.card;
    final remaining = formatHighspeedRemaining(widget.controller.remaining);
    return Tooltip(
      message: widget.remainingLabel(remaining),
      child: Semantics(
        label: card == null
            ? widget.remainingLabel(remaining)
            : widget.expiresAtLabel(formatHighspeedClock(card.expiresAt)),
        excludeSemantics: true,
        child: Padding(
          key: const ValueKey('composer.highspeed.countdown'),
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 6),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(
                Icons.alarm,
                size: 16,
                color: theme.colorScheme.onSurfaceVariant,
              ),
              const SizedBox(width: 4),
              Text(
                remaining,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
