import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' hide Row;
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import 'share_hub.dart';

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
                message: s.error ?? r.conversationShareErrorServiceUnavailable,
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
          ReevButton(
            expand: true,
            label: r.conversationShareTrigger,
            icon: const Icon(Icons.ios_share),
            onPressed: () async {
              if (s.attempt == null) {
                // Retired attempt (3211/3212): re-preflight mints a new one.
                if (!await ctl.preflight()) return;
              }
              await ctl.publish(title: _title.text.trim(), accessMode: _mode);
            },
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
