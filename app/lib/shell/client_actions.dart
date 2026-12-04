import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
import 'mention_hub.dart' show isHubBroadcastEvent;
import 'model_picker.dart' show ModelPickerBody;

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

/// Model picker sheet for the openModelPicker client action. The list is the
/// session snapshot's settings.model.available (grouped by provider); a pick
/// commits with the switchModelConfig command. With no provider connected it
/// shows the setup entries instead of an empty sheet.
class ModelPickerSheet extends ConsumerWidget {
  const ModelPickerSheet({super.key, required this.sessionId});
  final String sessionId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final catalog = ref.watch(sessionModelCatalogProvider(sessionId));
    // Nothing to pick: the setup entries (sign in / add a key) instead of an
    // empty list.
    if (catalog.models.isEmpty) return const ModelSetupSheet();
    return ModelPickerBody(sessionId: sessionId, catalog: catalog);
  }
}

/// No provider connected: sign in with ChatGPT or add an API key (model
/// settings). Reuses existing strings; dedicated copy needs approved keys.
class ModelSetupSheet extends StatelessWidget {
  const ModelSetupSheet({super.key});
  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final nav = Navigator.of(context);
    final root = rootKey.currentContext ?? context;
    return SafeArea(
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        ListTile(
          key: const ValueKey('modelSetup.signIn'),
          minTileHeight: 48,
          leading: const Icon(Icons.account_circle_outlined),
          title: Text(r.accountName('ChatGPT')),
          onTap: () {
            nav.pop();
            GoRouter.of(root).push(Routes.signInChatGpt);
          },
        ),
        ListTile(
          key: const ValueKey('modelSetup.manage'),
          minTileHeight: 48,
          leading: const Icon(Icons.key_outlined),
          title: Text(r.chatToolbarModelManageModels),
          onTap: () {
            nav.pop();
            GoRouter.of(root).push(Routes.settingsModels);
          },
        ),
      ]),
    );
  }
}

/// Composer "Manage models" entry: the setup sheet (sign in / add key).
void openModelSetup(BuildContext context) {
  showModalBottomSheet<void>(
    context: context,
    showDragHandle: true,
    builder: (_) => const ModelSetupSheet(),
  );
}
