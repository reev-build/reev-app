import 'package:material_ui/material_ui.dart';

import '../l10n/app_localization.dart';

/// Shown instead of silently falling back to a saved connection when the
/// embedded hub fails to start. Shows the reason, Retry, and an explicit
/// "Reset local data" action behind a confirm dialog.
class RuntimeStartFailedPanel extends StatelessWidget {
  const RuntimeStartFailedPanel(
      {super.key, required this.reason, required this.onRetry, required this.onReset});
  final String reason;
  final VoidCallback onRetry;
  final Future<void> Function() onReset;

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
    if (ok == true) await onReset();
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final text = reason.length > 300 ? '${reason.substring(0, 300)}…' : reason;
    return SafeArea(
      bottom: false,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.5),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(16),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(r.runtimeStartFailed, style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 8),
            Directionality(
              textDirection: TextDirection.ltr,
              child: Text(text,
                  key: const Key('runtime-start-reason'),
                  style: Theme.of(context).textTheme.bodySmall),
            ),
            const SizedBox(height: 12),
            Wrap(spacing: 8, runSpacing: 8, children: [
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
                child: FilledButton(
                    key: const Key('runtime-retry'),
                    onPressed: onRetry,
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
