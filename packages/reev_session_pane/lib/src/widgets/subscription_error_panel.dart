/// SessionSubscriptionErrorPanel, ported from ui/src/v4/
/// SessionSubscriptionErrorPanel.tsx: when the subscription to a session fails
/// terminally, the conversation is replaced by the error and a way back, not
/// by a list that will never update. The original's Report-issue button needs
/// a feedback route the app does not have yet, so it is not rendered here.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import 'min_hit_target.dart';

class SubscriptionErrorPanel extends StatelessWidget {
  const SubscriptionErrorPanel({
    super.key,
    required this.error,
    this.onReconnect,
  });

  /// The failure as the transport reported it. Shown verbatim: it is the only
  /// thing that tells the user what went wrong.
  final String error;

  /// Re-subscribes (original: lease.store.retry()). Null hides the action
  /// rather than offering one that does nothing.
  final VoidCallback? onReconnect;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s4, vertical: ReevSpacing.s3),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              error,
              textAlign: TextAlign.center,
              // Original: font-mono, destructive, centred, wraps at any width.
              style: t.monoBase.copyWith(color: colors.destructive),
            ),
            if (onReconnect != null) ...[
              const SizedBox(height: ReevSpacing.s3),
              MinHitTarget(
                child: ReevButton(
                  key: const Key('subscription-error-reconnect'),
                  label: s.t('remoteReconnect'),
                  variant: ReevButtonVariant.ghost,
                  onPressed: onReconnect,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
