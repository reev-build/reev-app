import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' hide Row;
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import 'share_error.dart';
import 'share_hub.dart';
import 'share_issues.dart';

/// Publish-share bottom sheet (ext delta-41): preflight -> title + access
/// mode -> publish (progress events) -> success row (copy/open). Retries
/// reuse the idempotent attempt; retired attempts (3211/3212) re-preflight.
/// Import is gated off until ext delta-42 (capabilities.import).
Future<void> showShareSheet(
        BuildContext context, WorkspaceKey workspace, String sessionId) =>
    showReevSheet<void>(
      context: context,
      builder: (_) => ShareSheet(workspace: workspace, sessionId: sessionId),
    );

class ShareSheet extends ConsumerStatefulWidget {
  const ShareSheet({super.key, required this.workspace, required this.sessionId});
  final WorkspaceKey workspace;
  final String sessionId;
  @override
  ConsumerState<ShareSheet> createState() => _State();
}

class _State extends ConsumerState<ShareSheet> {
  final _title = TextEditingController();
  /// The chosen access mode, or null until the hub's capabilities name one.
  String? _mode;

  @override
  void initState() {
    super.initState();
    Future.microtask(() => ref.read(_prov.notifier).preflight());
  }

  @override
  void dispose() {
    _title.dispose();
    super.dispose();
  }

  get _prov => shareProvider((widget.workspace, widget.sessionId));

  String _modeLabel(r, String mode) => switch (mode) {
        'public_importable' => r.conversationSharePermissionLinkEditor,
        'public_readonly' => r.conversationSharePermissionLinkViewer,
        _ => r.conversationSharePermissionPrivate,
      };

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final type = context.typography;
    final colors = context.colors;
    final s = ref.watch(_prov);
    final ctl = ref.read(_prov.notifier);

    // The acknowledgment lives in the attempt, so a fresh attempt starts
    // unticked and the button follows the hub state rather than a local flag.
    final ack = s.attempt?.disclosureAcceptedAt != null;

    Widget body = const SizedBox.shrink();
    switch (s.phase) {
      case SharePhase.idle:
      case SharePhase.preflighting:
        body = Center(
            child: Padding(
          padding: const EdgeInsetsDirectional.all(24),
          child: ReevProgress(semanticLabel: r.conversationShareGeneratingLink),
        ));
      case SharePhase.publishing:
        body = Column(mainAxisSize: MainAxisSize.min, children: [
          ReevProgress(semanticLabel: r.conversationShareGeneratingLink),
          const SizedBox(height: 8),
          Text(r.conversationShareGeneratingLink,
              style: type.sm.copyWith(color: colors.foregroundSubtle)),
        ]);
      case SharePhase.success:
        body = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          ReevBadge(status: ReevBadgeStatus.success, label: r.conversationShareResultTitle),
          if (s.shareUrl != null) ...[
            const SizedBox(height: 8),
            ReevPathText(s.shareUrl!),
            const SizedBox(height: 8),
            Row(children: [
              Expanded(
                child: ReevButton(
                  variant: ReevButtonVariant.secondary,
                  label: r.conversationShareCopyLink,
                  icon: const Icon(Icons.copy),
                  onPressed: () async {
                    await Clipboard.setData(ClipboardData(text: s.shareUrl!));
                    if (context.mounted) {
                      ScaffoldMessenger.of(context).showSnackBar(
                          SnackBar(content: Text(r.conversationShareCopySucceeded)));
                    }
                  },
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: ReevButton(
                  label: r.conversationShareResultOpenInBrowser,
                  icon: const Icon(Icons.open_in_new),
                  onPressed: () => launchUrl(Uri.parse(s.shareUrl!),
                      mode: LaunchMode.externalApplication),
                ),
              ),
            ]),
          ],
        ]);
      case SharePhase.ready:
      case SharePhase.failed:
        // Access modes are the service's three, and only the ones the server
        // actually offered are selectable: publish validates accessMode against
        // the narrowed capabilities and answers feature_disabled otherwise
        // (service.rs:2450-2456), so offering a mode we invented is offering a
        // button that cannot work.
        final modes = [
          for (final m in shareAccessModes)
            if (s.capabilities?.accessModes.contains(m) == true) m,
        ];
        if (!modes.contains(_mode)) _mode = modes.isEmpty ? null : modes.first;
        final mode = _mode;
        // What the failure says, and what the user can still do. A pending
        // safety check is not an error and a rejection is not a retry.
        final failure = s.phase == SharePhase.failed
            ? shareFailureFor(r, s.error)
            : const ShareFailure();
        // The hub's preflight issues, grouped by turn and capped where it caps
        // them. A blocking issue is content that cannot be shared at all, so
        // Share goes inert instead of sending a publish that is certain to
        // fail; warnings are files that will be skipped and deferred ones are
        // re-checked at publish.
        final issueGroups = {
          for (final sev in ShareIssueSeverity.values)
            sev: shareIssueGroups(s.preflight, sev),
        };
        final blocked = issueGroups[ShareIssueSeverity.blocking]!.isNotEmpty;
        final canShare = ack && failure.canRetry && mode != null && !blocked;
        body = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (failure.stillWorking) ...[
            ReevBanner(
                kind: ReevBannerKind.progress,
                message: r.conversationShareGeneratingLink),
            const SizedBox(height: 8),
          ] else if (s.phase == SharePhase.failed) ...[
            ReevBanner(
                kind: ReevBannerKind.destructive,
                message: failure.text ?? r.conversationSharePublishFailed,
                dismissTooltip: r.chatElicitationDismiss,
                onDismiss: () {}),
            const SizedBox(height: 8),
          ],
          Text(r.conversationShareShareTitle,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          const SizedBox(height: 4),
          ReevTextField(controller: _title),
          const SizedBox(height: 12),
          Text(r.conversationSharePermissionLabel,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          const SizedBox(height: 4),
          for (final m in modes)
            RadioListTile<String>(
              value: m,
              groupValue: mode,
              onChanged: (v) => setState(() => _mode = v ?? m),
              title: Text(_modeLabel(r, m)),
              dense: true,
            ),
          const SizedBox(height: 12),
          // Preflight issues, blocking first. Each section says what the group
          // means; inside it the issues stay grouped by turn, because "which
          // turn has the problem" is what a blocked share is asking. Nothing
          // here prints a wire code.
          for (final severity in ShareIssueSeverity.values)
            if (issueGroups[severity]!.isNotEmpty) ...[
              ReevBanner(
                  kind: severity == ShareIssueSeverity.blocking
                      ? ReevBannerKind.warning
                      : ReevBannerKind.info,
                  message: shareIssueHeading(r, severity)),
              for (final group in issueGroups[severity]!)
                Padding(
                  padding: const EdgeInsetsDirectional.only(top: 2),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      for (final issue in group.issues)
                        if (shareIssueText(r, issue).isNotEmpty)
                          Padding(
                            padding:
                                const EdgeInsetsDirectional.only(start: 8, top: 2),
                            child: Text(shareIssueText(r, issue),
                                style: type.sm
                                    .copyWith(color: colors.foregroundSubtle)),
                          ),
                    ],
                  ),
                ),
              const SizedBox(height: 8),
            ],
          // Disclosure (reference parity): the areas to review, then a tick the
          // user gives themselves. Publish is disabled until it exists, and the
          // hub receives the moment of the tick, never the preflight moment.
          Text(r.conversationShareDisclosureScopeTrigger,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          const SizedBox(height: 4),
          Text(r.conversationShareDisclosureScopeTitle,
              style: type.sm.copyWith(color: colors.foreground)),
          const SizedBox(height: 2),
          Text(r.conversationShareDisclosureScopeReviewLabel,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          for (final area in [
            r.conversationShareDisclosureScopeConversation,
            r.conversationShareDisclosureScopeTools,
            r.conversationShareDisclosureScopeGenerated,
          ])
            Padding(
              padding: const EdgeInsetsDirectional.only(start: 8, top: 2),
              child: Text(area,
                  style: type.sm.copyWith(color: colors.foregroundSubtle)),
            ),
          const SizedBox(height: 6),
          Text(r.conversationShareDisclosureScopeSensitiveLabel,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          Padding(
            padding: const EdgeInsetsDirectional.only(start: 8, top: 2),
            child: Text(r.conversationShareDisclosureScopeSensitive,
                style: type.sm.copyWith(color: colors.foreground)),
          ),
          const SizedBox(height: 6),
          Text(r.conversationShareDisclosureScopeNote,
              style: type.caption.copyWith(color: colors.foregroundSubtle)),
          const SizedBox(height: 4),
          ReevCheckbox(
            value: ack,
            label: r.conversationShareDisclosureCheckbox,
            onChanged: (v) async {
              if (v != true) return;
              // A retired attempt (3211/3212) has none: the tick mints the
              // next one, so the acknowledgment and its attempt belong to the
              // same press.
              if (s.attempt == null) {
                if (!await ctl.preflight()) return;
                if (!mounted) return;
              }
              ctl.acknowledgeDisclosure();
            },
          ),
          const SizedBox(height: 12),
          Opacity(
            opacity: canShare ? 1 : 0.5,
            child: ReevButton(
              expand: true,
              label: r.conversationShareTrigger,
              icon: const Icon(Icons.ios_share),
              onPressed: canShare
                  ? () async {
                      if (s.attempt == null) {
                        // Retired attempt (3211/3212): re-preflight mints a new one.
                        if (!await ctl.preflight()) return;
                      }
                      // Always the mode the hub offered. The publish guard is
                      // hub-side: preflight stores a per-turn snapshot keyed by
                      // this workspace/session and publish sends it back, so a
                      // publish only works against a preflight the same hub
                      // process still remembers. This sheet always runs one
                      // before publishing (initState, and again after 3211/3212
                      // retires an attempt); a hub restart in between is the one
                      // case it cannot see, and the server's answer to an empty
                      // snapshot map is unverified.
                      await ctl.publish(title: _title.text.trim(), accessMode: mode!);
                    }
                  : null,
            ),
          ),
        ]);
    }
    return ReevSheet(
      title: Text(r.conversationSharePopoverTitle),
      child: Padding(
        padding: const EdgeInsetsDirectional.all(4),
        child: body,
      ),
    );
  }
}
