import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

import '../l10n/app_localization.dart';
import '../shell/markdown_context.dart';
import '../shell/mermaid_wiring.dart';
import 'home_screen.dart' show composerLabels;
import '../shell/attach.dart';
import '../shell/no_model_banner.dart';
import '../shell/client_actions.dart';

/// Composer identity for the active workspace (set after first-run connect).
final activeComposerBaseProvider =
    StateProvider<({WorkspaceKey workspace, ComposerScope scope})?>((_) => null);

/// State-backed session screen: conversation rows from reev_state rendered by
/// reev_timeline_rows, composer pinned at the bottom. Mounts through the
/// ReevSlots.session slot.
class ConversationScreen extends ConsumerWidget {
  const ConversationScreen({super.key, required this.sessionId});
  final String sessionId;

  /// Mount only the newest rows (perf: never build a 2000-row list).
  static const windowSize = 150;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final st = ref.watch(conversationProvider(sessionId));
    final base = ref.watch(activeComposerBaseProvider);
    final rows = st.snapshot?.rows.window ?? const [];
    final shown = rows.length > windowSize
        ? rows.sublist(rows.length - windowSize)
        : rows;
    final colors = context.colors;
    final pad = MediaQuery.viewPaddingOf(context);
    return ColoredBox(
      color: colors.background,
      child: Column(children: [
        Expanded(
          // reverse: the list is anchored to the newest row without jumpTo.
          child: ListView.builder(
            reverse: true,
            padding: EdgeInsets.fromLTRB(12, 12, 12, pad.top + 56),
            itemCount: shown.length,
            findChildIndexCallback: (k) {
              if (k is ValueKey<Object?>) {
                final i = shown.indexWhere((r) => r['rowId'] == k.value);
                return i < 0 ? null : shown.length - 1 - i;
              }
              return null;
            },
            itemBuilder: (c, i) {
              final row = shown[shown.length - 1 - i];
              return ReevConversationRowView(
                key: ValueKey(row['rowId']),
                row: row,
                assistantTextBuilder: (ctx, md, streaming) =>
                    MarkdownView(text: md, streaming: streaming, context: markdownContextFor(Localizations.localeOf(context).languageCode, ref.read(tableSaverProvider), mermaid: ref.read(mermaidServiceProvider))),
              );
            },
          ),
        ),
        if (base != null) const NoModelBanner(),
        if (base != null)
          Padding(
            padding: EdgeInsets.fromLTRB(12, 4, 12, 8 + pad.bottom),
            child: ReevComposerView(
              composerKey: ComposerKey(base.workspace, base.scope, sessionId),
              labels: composerLabels(context.r, hint: ComposerHintKind.followUp),
              onAttach: () => pickComposerAttachment(context, ref,
                  ComposerKey(base.workspace, base.scope, sessionId)),
              onClientAction: (a) => handleClientAction(a),
              onManageModels: () => openModelSetup(context),
            ),
          ),
      ]),
    );
  }
}
