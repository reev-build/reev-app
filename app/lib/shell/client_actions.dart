import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
import 'host_services.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;
import 'model_switch.dart';

/// Delta-39 clientAction handling. UI-owned slash commands (/review, /model)
/// are intercepted hub-side: the sendText ACK carries
/// {type:'clientAction', action:{...}} and no turn starts. Async opens arrive
/// as broadcast event 'ui/openRequest' with the same payload (turnId may be
/// set). Unknown action types are ignored (additive contract).
///
/// Two entry points:
/// - ReevComposerView.onClientAction (sync, from the ACK) calls
///   [handleClientAction].
/// - [clientActionBroadcastListenerProvider] (async opens) is wired once near
///   the shell root via ref.watch in workspace_shell.
void handleClientAction(Map<String, dynamic> action) {
  final ctx = rootKey.currentContext;
  if (ctx == null) return;
  final sessionId = action['sessionId'] as String?;
  switch (action['type']) {
    case 'openReview':
      final turnId = action['turnId'] as String?;
      if (turnId != null) {
        ctx.push(Routes.review(turnId, sessionId: sessionId));
      } else if (sessionId != null) {
        ctx.push(Routes.reviewSession(sessionId));
      }
    case 'openModelPicker':
      if (sessionId == null) return;
      showModalBottomSheet<void>(
        context: ctx,
        showDragHandle: true,
        builder: (_) => ModelPickerSheet(sessionId: sessionId),
      );
    default:
    // Unknown action type: ignore (additive contract).
  }
}

/// Listens for async 'ui/openRequest' broadcast events and routes them
/// through [handleClientAction]. Wire once near the shell root:
/// ref.watch(clientActionBroadcastListenerProvider).
final clientActionBroadcastListenerProvider = Provider<void>((ref) {
  StreamSubscription<Object?>? sub;
  try {
    final t = ref.watch(conversationTransportProvider);
    if (t is ReevWsConversationTransport) {
      sub = t.client.events.listen((e) {
        if (!isHubBroadcastEvent(e, 'ui', 'openRequest')) return;
        final p = e.payload;
        if (p is! Map) return;
        final data = p['data'];
        if (data is Map) {
          handleClientAction(data.cast<String, dynamic>());
        }
      });
    }
  } on UnimplementedError {
    // Tests/fixtures without a WS transport.
  }
  ref.onDispose(() => sub?.cancel());
});

/// Model picker sheet for the openModelPicker client action. Selection
/// commits via ModelSwitchController.switchModel (host/session/setModel,
/// the app-side switchModelConfig wrapper).
class ModelPickerSheet extends ConsumerWidget {
  const ModelPickerSheet({super.key, required this.sessionId});
  final String sessionId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final colors = context.colors;
    final catalog = ref.watch(modelCatalogProvider);
    final multi = catalog.providers.length > 1;
    String prov(String id) =>
        catalog.providers.firstWhere((p) => p.id == id).label;
    final all = [
      for (final p in catalog.providers) ...catalog.modelsOf(p.id),
    ];
    return SafeArea(
      child: ListView(
        shrinkWrap: true,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 8, 20, 8),
            child: Text(r.composerModel,
                style: TextStyle(
                    fontSize: 16,
                    fontWeight: FontWeight.w600,
                    color: colors.foreground)),
          ),
          for (final m in all)
            ListTile(
              title: Text(multi ? '${m.label} · ${prov(m.providerId)}' : m.label),
              onTap: () {
                unawaited(ref
                    .read(modelSwitchProvider(sessionId).notifier)
                    .switchModel(m.providerId, m.id, propagate: false));
                Navigator.of(context).pop();
              },
            ),
        ],
      ),
    );
  }
}
