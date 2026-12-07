import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../screens/state_session_controller.dart' show permissionOptionLabel;
import 'hub_error_text.dart';
import 'pending_approvals.dart';

/// One waiting request, with Allow and Deny taken from the options it offered.
///
/// Both buttons send the request's own optionId. Nothing is constructed: a request that offered no
/// allow gets no Allow button, and the host refuses an invented id anyway. An answer the host does not
/// accept leaves the row in place and says so - a row that disappears on a refused answer tells the
/// person their tap worked.
class ApprovalAnswerCard extends ConsumerWidget {
  const ApprovalAnswerCard({super.key, required this.approval});

  final PendingApproval approval;

  Future<void> _answer(BuildContext context, WidgetRef ref, ApprovalOption option) async {
    final answer = ref.read(approvalAnswerProvider);
    if (answer == null) return;
    try {
      final ack =
          await answer(approval.sessionId, approval.interactionId, option.optionId);
      final resolved = ack.isAdmitted ||
          (ack.status == 'noop' && ack.reasonCode == 'proto.alreadyResolved');
      if (resolved) {
        ref.read(pendingApprovalsProvider.notifier).remove(approval.interactionId);
        return;
      }
      throw rs.TransportError(
          rs.TransportErrorKind.other,
          'resolveInteraction ${ack.status} ${ack.reasonCode ?? ''}');
    } catch (e) {
      if (!context.mounted) return;
      ReevToaster.show(
        context,
        message: commandErrorText(context, e),
        kind: ReevToastKind.warning,
      );
    }
  }

  String _label(BuildContext context, ApprovalOption o) {
    final l = Localizations.of<ReevL10n>(context, ReevL10n);
    if (l == null) return o.kind;
    return permissionOptionLabel(l, o.kind, '') ?? o.kind;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final allow = approval.allow, deny = approval.deny;
    // No answer route, or no usable option: this row could only be a label pretending to be a
    // control, which is the defect this card exists to end.
    if (ref.watch(approvalAnswerProvider) == null) return const SizedBox.shrink();
    if (allow == null && deny == null) return const SizedBox.shrink();
    final colors = context.colors;
    final title = (approval.toolName?.isNotEmpty ?? false)
        ? approval.toolName!
        : (approval.title ?? '');
    return Container(
      key: Key('approval-card-${approval.interactionId}'),
      margin: const EdgeInsets.fromLTRB(16, 12, 16, 0),
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: colors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(title,
              style: context.typography.base,
              maxLines: 2,
              overflow: TextOverflow.ellipsis),
          const SizedBox(height: 8),
          Row(
            children: [
              if (deny != null)
                TextButton(
                  key: Key('approval-deny-${approval.interactionId}'),
                  onPressed: () => _answer(context, ref, deny),
                  child: Text(_label(context, deny)),
                ),
              if (allow != null)
                TextButton(
                  key: Key('approval-allow-${approval.interactionId}'),
                  onPressed: () => _answer(context, ref, allow),
                  child: Text(_label(context, allow)),
                ),
            ],
          ),
        ],
      ),
    );
  }
}
