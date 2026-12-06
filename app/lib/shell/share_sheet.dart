import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' hide Row;
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import 'hub_error_text.dart';
import 'share_hub.dart';

/// A failed share as the user reads it. A hub fault (`reev.error.<CODE>`)
/// gets the sentence the app already has for that code; anything else gets
/// [fallback] - the generic "could not generate the link" line - instead of a
/// raw exception string or a cause nobody verified. The raw text still goes to
/// the log, so a support report can name what the hub actually said.
String shareFailureText(BuildContext context, String? error,
    {required String fallback}) {
  final raw = error?.trim() ?? '';
  if (raw.isEmpty) return fallback;
  debugPrint('[reev.share] failed: $raw');
  return hubErrorText(context, raw, fallback: fallback);
}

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
  String _mode = 'linkViewer';
  bool _seeded = false;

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
        'private' => r.conversationSharePermissionPrivate,
        'linkEditor' => r.conversationSharePermissionLinkEditor,
        _ => r.conversationSharePermissionLinkViewer,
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

    // Default title from preflight (once, until the user types).
    if (!_seeded && s.phase == SharePhase.ready) {
      _seeded = true;
      final t = '${s.preflight?['suggestedTitle'] ?? s.preflight?['title'] ?? ''}';
      if (t.isNotEmpty) _title.text = t;
      final modes = s.capabilities?.accessModes ?? const <String>[];
      if (modes.isNotEmpty && !modes.contains(_mode)) _mode = modes.first;
    }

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
        final modes = s.capabilities?.accessModes.isNotEmpty == true
            ? s.capabilities!.accessModes
            : const ['private', 'linkViewer', 'linkEditor'];
        body = Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (s.phase == SharePhase.failed) ...[
            ReevBanner(
                kind: ReevBannerKind.destructive,
                message: shareFailureText(context, s.error,
                    fallback: r.conversationSharePublishFailed),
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
              groupValue: _mode,
              onChanged: (v) => setState(() => _mode = v ?? m),
              title: Text(_modeLabel(r, m)),
              dense: true,
            ),
          const SizedBox(height: 12),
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
            opacity: ack ? 1 : 0.5,
            child: ReevButton(
              expand: true,
              label: r.conversationShareTrigger,
              icon: const Icon(Icons.ios_share),
              onPressed: ack
                  ? () async {
                      if (s.attempt == null) {
                        // Retired attempt (3211/3212): re-preflight mints a new one.
                        if (!await ctl.preflight()) return;
                      }
                      await ctl.publish(title: _title.text.trim(), accessMode: _mode);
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
