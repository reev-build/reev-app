import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart' show ReevL10n;

import '../l10n/app_localization.dart';
import 'runtime_channel.dart' show HubStartFailure;

/// Shown instead of silently falling back to a saved connection when the
/// embedded hub fails to start. Shows a sentence in the reader's language, the
/// raw diagnostic behind a tap, Retry, and an explicit "Reset local data"
/// action behind a confirm dialog.
///
/// The sentence is chosen from [HubStartFailure], the kind the channel records,
/// so a wire message is never what the user reads as the reason. The raw text is
/// kept - it is what a bug report needs - but only inside the disclosure, and
/// never as the message: a kind this panel has not been taught gets the generic
/// sentence and the same disclosure.
class RuntimeStartFailedPanel extends StatefulWidget {
  const RuntimeStartFailedPanel(
      {super.key,
      required this.reason,
      this.failure,
      required this.onRetry,
      required this.onReset});

  /// The raw diagnostic. Never drawn as the message.
  final String reason;

  /// Why the start failed, as a kind. Null when nothing recorded one (the FFI
  /// path, or a caller that only ever had a string).
  final HubStartFailure? failure;

  final VoidCallback onRetry;
  final Future<void> Function()? onReset;

  @override
  State<RuntimeStartFailedPanel> createState() =>
      _RuntimeStartFailedPanelState();
}

class _RuntimeStartFailedPanelState extends State<RuntimeStartFailedPanel> {
  bool _details = false;

  /// One localized sentence per kind the code can produce. Everything else -
  /// including a null kind - takes the generic line, so a kind added later
  /// shows a generic sentence rather than an English one.
  String _sentence(ReevL10n r) => switch (widget.failure) {
        HubStartFailure.timedOut => r.runtimeStartFailedTimedOut,
        HubStartFailure.failed => r.runtimeStartFailedReported,
        HubStartFailure.platform => r.runtimeStartFailedPlatform,
        HubStartFailure.pluginMissing => r.runtimeStartFailedNoPlugin,
        null => r.runtimeStartFailedUnknown,
      };

  Future<void> _confirmReset(BuildContext context) async {
    final r = context.r;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(r.runtimeResetConfirmTitle),
        content: Text(r.runtimeResetConfirmBody),
        actions: [
          TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(r.commonCancel)),
          TextButton(
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text(r.runtimeResetConfirmAction)),
        ],
      ),
    );
    if (ok == true) await widget.onReset?.call();
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final raw = widget.reason;
    final text = raw.length > 300 ? '${raw.substring(0, 300)}…' : raw;
    return SafeArea(
      bottom: false,
      child: ConstrainedBox(
        constraints: BoxConstraints(
            maxHeight: MediaQuery.sizeOf(context).height * 0.5),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child:
              Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(r.runtimeStartFailed,
                style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 8),
            Text(_sentence(r),
                key: const Key('runtime-start-sentence'),
                style: Theme.of(context).textTheme.bodyMedium),
            if (text.isNotEmpty) ...[
              const SizedBox(height: 4),
              Align(
                alignment: AlignmentDirectional.centerStart,
                // A tap, not a hover: this is a phone.
                child: TextButton(
                  key: const Key('runtime-details-toggle'),
                  onPressed: () => setState(() => _details = !_details),
                  child: Text(r.runtimeErrorDetails),
                ),
              ),
              if (_details)
                Directionality(
                  textDirection: TextDirection.ltr,
                  child: Text(text,
                      key: const Key('runtime-start-reason'),
                      style: Theme.of(context).textTheme.bodySmall),
                ),
            ],
            const SizedBox(height: 12),
            Wrap(spacing: 8, runSpacing: 8, children: [
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
                child: FilledButton(
                    key: const Key('runtime-retry'),
                    onPressed: widget.onRetry,
                    child: Text(r.commonRetry)),
              ),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
                child: OutlinedButton(
                    key: const Key('runtime-reset'),
                    onPressed: () => _confirmReset(context),
                    child: Text(r.runtimeResetLabel)),
              ),
            ]),
          ]),
        ),
      ),
    );
  }
}
